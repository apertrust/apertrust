// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
// Copyright (C) 2019-2026  darktable developers (reload_defaults from src/iop/lens.cc)
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <http://www.gnu.org/licenses/>.

// lensfun 0.3.4's own answers, for apertrust-lensfun's tests to hold the port to
// (decision 165). A development-only helper: built by hand against Homebrew's lensfun
// 0.3.4, outside the Cargo workspace, never built by cargo or CI, never shipped. How to
// build and run it is in README.md beside it.
//
//   lensfun-dump lookup DATA_DIR QUERIES   the ordered lookup lists for each query
//   lensfun-dump names DATA_DIR            GuessParameters on each lens's model alone
//   lensfun-dump unicode                   GLib's lower case, case folding and spaces
//   lensfun-dump interpolate DATA_DIR EXTRA QUERIES
//                                          each lens's calibrations interpolated
//   lensfun-dump modifier DATA_DIR EXTRA QUERIES
//                                          each modifier's constants, callbacks, automatic
//                                          scale and pixels
//   lensfun-dump maps                      each map's function on a table of points
//   lensfun-dump defaults DATA_DIR QUERIES what darktable's reload_defaults asks lensfun
//                                          for each photo's EXIF, and its answers
//   lensfun-dump choices DATA_DIR QUERIES  the camera and lens lists darktable's GUI shows,
//                                          and what a choice of one writes
//
// DATA_DIR is a folder of lensfun's XML files, read in name order, each with
// lfDatabase::Load (filename), so no system database or update folder is read; EXTRA is one
// more file read after them.

#include <glib.h>

#include <algorithm>
#include <cfloat>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <set>
#include <string>
#include <vector>

#include <dirent.h>

// The modifier's constants and callbacks, and its maps' functions, are private members of
// lfModifier; the helper reads them as lensfun's own code does.
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wkeyword-macro"
#define private public
#include <lensfun.h>
#undef private
#pragma clang diagnostic pop

// lensfunprv.h's callbacks, which lensfun does not install, as it declares them.
struct lfSubpixelCallbackData : public lfCallbackData
{
    lfSubpixelCoordFunc callback;
};

struct lfCoordCallbackData : public lfCallbackData
{
    lfModifyCoordFunc callback;
};

struct lfColorCallbackData : public lfCallbackData
{
    lfModifyColorFunc callback;
};

// Text as the fixtures write it: a backslash, a tab, a line end and every other control
// byte escaped, so a field is one line's tab-separated column, and a space at the end,
// which a line's last field would lose to the pre-commit hooks.
static std::string escape (const char *text)
{
    std::string out;
    if (!text)
        return out;
    for (const unsigned char *p = (const unsigned char *)text; *p; p++)
    {
        char buffer [8];
        if (*p == '\\')
            out += "\\\\";
        else if (*p == '\t')
            out += "\\t";
        else if (*p == '\n')
            out += "\\n";
        else if (*p < 0x20 || *p == 0x7f || (*p == ' ' && !p [1]))
        {
            snprintf (buffer, sizeof (buffer), "\\x%02x", *p);
            out += buffer;
        }
        else
            out += char (*p);
    }
    return out;
}

// The reverse of escape, for the queries' fields.
static std::string unescape (const std::string &text)
{
    std::string out;
    for (size_t i = 0; i < text.size (); i++)
    {
        if (text [i] != '\\' || i + 1 == text.size ())
        {
            out += text [i];
            continue;
        }
        char next = text [++i];
        if (next == 't')
            out += '\t';
        else if (next == 'n')
            out += '\n';
        else if (next == 'x' && i + 2 < text.size ())
        {
            out += char (strtol (text.substr (i + 1, 2).c_str (), NULL, 16));
            i += 2;
        }
        else
            out += next;
    }
    return out;
}

static std::vector<std::string> split_tabs (const std::string &line)
{
    std::vector<std::string> fields;
    size_t start = 0;
    for (;;)
    {
        size_t tab = line.find ('\t', start);
        fields.push_back (line.substr (start, tab == std::string::npos ? tab : tab - start));
        if (tab == std::string::npos)
            return fields;
        start = tab + 1;
    }
}

static lfDatabase *load (const char *folder)
{
    std::vector<std::string> names;
    DIR *dir = opendir (folder);
    if (!dir)
    {
        fprintf (stderr, "cannot open %s\n", folder);
        exit (1);
    }
    while (struct dirent *entry = readdir (dir))
    {
        std::string name = entry->d_name;
        if (name.size () > 4 && name.compare (name.size () - 4, 4, ".xml") == 0)
            names.push_back (name);
    }
    closedir (dir);
    std::sort (names.begin (), names.end ());

    lfDatabase *db = new lfDatabase ();
    for (size_t i = 0; i < names.size (); i++)
    {
        std::string path = std::string (folder) + "/" + names [i];
        if (db->Load (path.c_str ()) != LF_NO_ERROR)
        {
            fprintf (stderr, "lensfun refuses %s\n", path.c_str ());
            exit (1);
        }
    }
    return db;
}

// A field that is empty passed as NULL, as lensfun reads an empty maker or model.
static const char *field (const std::string &text)
{
    return text.empty () ? NULL : text.c_str ();
}

static void print_cameras (const lfCamera **cameras)
{
    for (int i = 0; cameras && cameras [i]; i++)
    {
        const lfCamera *c = cameras [i];
        printf ("=\t%d\t%s\t%s\t%s\t%s\t%.9g\n", c->Score, escape (c->Maker).c_str (),
                escape (c->Model).c_str (), escape (c->Variant).c_str (),
                escape (c->Mount).c_str (), c->CropFactor);
    }
}

static void print_lenses (const lfLens **lenses)
{
    for (int i = 0; lenses && lenses [i]; i++)
    {
        const lfLens *l = lenses [i];
        printf ("=\t%d\t%s\t%s\t%.9g\n", l->Score, escape (l->Maker).c_str (),
                escape (l->Model).c_str (), l->CropFactor);
    }
}

// FindLenses (camera, maker, model, flags)'s pattern, as it builds it before searching.
static void print_pattern (const lfCamera *camera, const char *maker, const char *model)
{
    if (maker && !*maker)
        maker = NULL;
    if (model && !*model)
        model = NULL;
    lfLens lens;
    lens.SetMaker (maker);
    lens.SetModel (model);
    if (camera)
        lens.AddMount (camera->Mount);
    lens.GuessParameters ();
    printf ("pattern\t%.9g\t%.9g\t%.9g\t%.9g\n", lens.MinFocal, lens.MaxFocal,
            lens.MinAperture, lens.MaxAperture);
}

// Each query echoed, then its answers, one a line, in lensfun's order:
//   cameras MAKER MODEL FLAGS
//     = SCORE MAKER MODEL VARIANT MOUNT CROP           FindCamerasExt (maker, model, flags)
//   lenses MOUNT CROP MAKER MODEL FLAGS
//     pattern MINF MAXF MINA MAXA                      the pattern GuessParameters fills
//     = SCORE MAKER MODEL CROP                         FindLenses (camera, maker, model, flags)
//   chain MAKER MODEL LENS FLAGS
//     the first camera FindCamerasExt (maker, model, 0) finds, as cameras lists it,
//     then FindLenses (that camera, NULL, lens, flags) as lenses lists it
// No line ends in white space, so a FLAGS column ends each query and a crop factor each
// answer. lenses' camera has MOUNT and CROP alone, which is all FindLenses reads of it; a MOUNT
// of "-" is no camera.
static int lookup (const char *folder, const char *queries)
{
    lfDatabase *db = load (folder);
    FILE *in = fopen (queries, "r");
    if (!in)
    {
        fprintf (stderr, "cannot open %s\n", queries);
        return 1;
    }
    char buffer [4096];
    while (fgets (buffer, sizeof (buffer), in))
    {
        std::string line = buffer;
        if (!line.empty () && line [line.size () - 1] == '\n')
            line.erase (line.size () - 1);
        if (line.empty () || line [0] == '#')
            continue;
        std::vector<std::string> f = split_tabs (line);
        for (size_t i = 1; i < f.size (); i++)
            f [i] = unescape (f [i]);
        printf ("%s\n", line.c_str ());
        if (f [0] == "cameras" && f.size () == 4)
        {
            const lfCamera **cameras =
                db->FindCamerasExt (field (f [1]), field (f [2]), atoi (f [3].c_str ()));
            print_cameras (cameras);
            lf_free (cameras);
        }
        else if (f [0] == "lenses" && f.size () == 6)
        {
            lfCamera camera;
            const lfCamera *with = NULL;
            if (f [1] != "-")
            {
                camera.SetMount (f [1].c_str ());
                camera.CropFactor = float (g_ascii_strtod (f [2].c_str (), NULL));
                with = &camera;
            }
            print_pattern (with, field (f [3]), field (f [4]));
            const lfLens **lenses =
                db->FindLenses (with, field (f [3]), field (f [4]), atoi (f [5].c_str ()));
            print_lenses (lenses);
            lf_free (lenses);
        }
        else if (f [0] == "chain" && f.size () == 5)
        {
            const lfCamera **cameras = db->FindCamerasExt (field (f [1]), field (f [2]), 0);
            if (cameras)
            {
                const lfCamera *first [] = { cameras [0], NULL };
                print_cameras (first);
                const lfLens **lenses = db->FindLenses (cameras [0], NULL, field (f [3]),
                                                        atoi (f [4].c_str ()));
                print_lenses (lenses);
                lf_free (lenses);
            }
            lf_free (cameras);
        }
        else
        {
            fprintf (stderr, "not a query: %s\n", line.c_str ());
            return 1;
        }
    }
    fclose (in);
    delete db;
    return 0;
}

// For each lens of the database, in its order: GuessParameters on a lens of that model
// alone, so its numbers are the name's (_lf_parse_lens_name), and the model.
//   MINF MAXF MINA MODEL
static int names (const char *folder)
{
    lfDatabase *db = load (folder);
    const lfLens *const *lenses = db->GetLenses ();
    for (int i = 0; lenses && lenses [i]; i++)
    {
        lfLens lens;
        lens.SetModel (lenses [i]->Model);
        lens.GuessParameters ();
        printf ("%.9g\t%.9g\t%.9g\t%s\n", lens.MinFocal, lens.MaxFocal, lens.MinAperture,
                escape (lenses [i]->Model).c_str ());
    }
    delete db;
    return 0;
}

// Every code point whose GLib lower case or case folding is not itself, or that GLib
// reads as white space: CP LOWER FOLD SPACE, each in hexadecimal, FOLD's code points
// separated by spaces.
static int unicode ()
{
    for (gunichar c = 0; c < 0x110000; c++)
    {
        if (c >= 0xd800 && c < 0xe000)
            continue;
        gchar utf8 [8];
        gint len = g_unichar_to_utf8 (c, utf8);
        gchar *fold = g_utf8_casefold (utf8, len);
        gunichar lower = g_unichar_tolower (c);
        gboolean space = g_unichar_isspace (c);
        glong count = 0;
        gunichar *folded = g_utf8_to_ucs4_fast (fold, -1, &count);
        bool same = count == 1 && folded [0] == c;
        if (c != 0 && (lower != c || !same || space))
        {
            printf ("%04X\t%04X\t", c, lower);
            for (glong i = 0; i < count; i++)
                printf (i ? " %04X" : "%04X", folded [i]);
            printf ("\t%d\n", space ? 1 : 0);
        }
        g_free (folded);
        g_free (fold);
    }
    return 0;
}

// A float as the fixtures write it, enough digits to read back the same float; NaN as "nan",
// whatever its sign, and the infinities as "inf" and "-inf".
static void put (float value)
{
    if (std::isnan (value))
        printf ("\tnan");
    else
        printf ("\t%.9g", value);
}

// A double as the fixtures write it, enough digits to read back the same double.
static void put (double value)
{
    if (std::isnan (value))
        printf ("\tnan");
    else
        printf ("\t%.17g", value);
}

// The lens a "lens MAKER MODEL CROP" line names: the database's entry of that maker and
// model, as written, and crop factor, read as a float.
static const lfLens *find_lens (lfDatabase *db, const std::vector<std::string> &f)
{
    const lfLens *const *lenses = db->GetLenses ();
    float crop = strtof (f [3].c_str (), NULL);
    for (int i = 0; lenses && lenses [i]; i++)
    {
        const lfLens *l = lenses [i];
        if (l->Maker && l->Model && f [1] == l->Maker && f [2] == l->Model && l->CropFactor == crop)
            return l;
    }
    fprintf (stderr, "no lens %s / %s / %s\n", f [1].c_str (), f [2].c_str (), f [3].c_str ());
    exit (1);
}

// The database of DATA_DIR, with EXTRA read after it.
static lfDatabase *load_with (const char *folder, const char *extra)
{
    lfDatabase *db = load (folder);
    if (db->Load (extra) != LF_NO_ERROR)
    {
        fprintf (stderr, "lensfun refuses %s\n", extra);
        exit (1);
    }
    return db;
}

// Each interpolation by focal length at FOCAL, a line each:
//   distortion MODEL FOCAL K1 K2 K3            InterpolateDistortion, or "distortion -"
//   tca MODEL FOCAL T1 .. T6                   InterpolateTCA
//   realfocal FOCAL REAL                       InterpolateRealFocal
//   fov FOCAL FOV                              InterpolateFov
static void print_focal (const lfLens *lens, float focal)
{
    printf ("focal");
    put (focal);
    printf ("\n");
    lfLensCalibDistortion d;
    if (lens->InterpolateDistortion (focal, d))
    {
        printf ("distortion\t%d", d.Model);
        put (d.Focal);
        for (int i = 0; i < 3; i++)
            put (d.Terms [i]);
        printf ("\n");
    }
    else
        printf ("distortion\t-\n");
    lfLensCalibTCA t;
    if (lens->InterpolateTCA (focal, t))
    {
        printf ("tca\t%d", t.Model);
        put (t.Focal);
        for (int i = 0; i < 6; i++)
            put (t.Terms [i]);
        printf ("\n");
    }
    else
        printf ("tca\t-\n");
    lfLensCalibRealFocal r;
    if (lens->InterpolateRealFocal (focal, r))
    {
        printf ("realfocal");
        put (r.Focal);
        put (r.RealFocal);
        printf ("\n");
    }
    else
        printf ("realfocal\t-\n");
    // Deprecated in 0.3.4, but GetRealFocalLength still reads it.
    lfLensCalibFov v;
#pragma clang diagnostic push
#pragma clang diagnostic ignored "-Wdeprecated-declarations"
    bool fov = lens->InterpolateFov (focal, v);
#pragma clang diagnostic pop
    if (fov)
    {
        printf ("fov");
        put (v.Focal);
        put (v.FieldOfView);
        printf ("\n");
    }
    else
        printf ("fov\t-\n");
}

// InterpolateVignetting at FOCAL, APERTURE and DISTANCE:
//   vignetting FOCAL APERTURE DISTANCE
//   = MODEL FOCAL APERTURE DISTANCE K1 K2 K3, or "= -"
static void print_vignetting (const lfLens *lens, float focal, float aperture, float distance)
{
    printf ("vignetting");
    put (focal);
    put (aperture);
    put (distance);
    printf ("\n");
    lfLensCalibVignetting v;
    if (lens->InterpolateVignetting (focal, aperture, distance, v))
    {
        printf ("=\t%d", v.Model);
        put (v.Focal);
        put (v.Aperture);
        put (v.Distance);
        for (int i = 0; i < 3; i++)
            put (v.Terms [i]);
        printf ("\n");
    }
    else
        printf ("=\t-\n");
}

static void add_focal (std::set<float> &focals, float focal)
{
    if (focal > 0)
        focals.insert (focal);
}

// The settings "auto" asks for, from the lens's calibrations: by focal length, every focal
// length calibrated, the midpoints between them, a third of the way into the first gap, the
// lens's range, and below and above every calibration; for vignetting, every calibration
// exactly and nudged by less than 0.0001 in distance, then a grid of focal lengths,
// apertures and distances inside the calibrations, between them and beyond them.
static void print_auto (const lfLens *lens)
{
    std::set<float> calibrated;
    for (int i = 0; lens->CalibDistortion && lens->CalibDistortion [i]; i++)
        add_focal (calibrated, lens->CalibDistortion [i]->Focal);
    for (int i = 0; lens->CalibTCA && lens->CalibTCA [i]; i++)
        add_focal (calibrated, lens->CalibTCA [i]->Focal);
    for (int i = 0; lens->CalibVignetting && lens->CalibVignetting [i]; i++)
        add_focal (calibrated, lens->CalibVignetting [i]->Focal);
    for (int i = 0; lens->CalibRealFocal && lens->CalibRealFocal [i]; i++)
        add_focal (calibrated, lens->CalibRealFocal [i]->Focal);
    for (int i = 0; lens->CalibFov && lens->CalibFov [i]; i++)
        add_focal (calibrated, lens->CalibFov [i]->Focal);

    std::set<float> focals (calibrated);
    std::vector<float> sorted (calibrated.begin (), calibrated.end ());
    for (size_t i = 0; i + 1 < sorted.size (); i++)
        add_focal (focals, (sorted [i] + sorted [i + 1]) / 2);
    if (sorted.size () >= 2)
        add_focal (focals, sorted [0] + (sorted [1] - sorted [0]) / 3);
    if (!sorted.empty ())
    {
        add_focal (focals, sorted.front () * 0.5f);
        add_focal (focals, sorted.front () - 0.5f);
        add_focal (focals, sorted.back () + 1);
        add_focal (focals, sorted.back () * 2);
    }
    add_focal (focals, lens->MinFocal);
    add_focal (focals, lens->MaxFocal);
    for (std::set<float>::iterator f = focals.begin (); f != focals.end (); ++f)
        print_focal (lens, *f);

    if (!lens->CalibVignetting)
        return;
    std::set<float> apertures, distances;
    for (int i = 0; lens->CalibVignetting [i]; i++)
    {
        const lfLensCalibVignetting *c = lens->CalibVignetting [i];
        print_vignetting (lens, c->Focal, c->Aperture, c->Distance);
        print_vignetting (lens, c->Focal, c->Aperture * 1.00001f, c->Distance);
        apertures.insert (c->Aperture);
        distances.insert (c->Distance);
    }
    std::vector<float> a (apertures.begin (), apertures.end ());
    std::vector<float> d (distances.begin (), distances.end ());
    std::vector<float> fs, as, ds;
    fs.push_back (lens->MinFocal);
    if (sorted.size () >= 2)
        fs.push_back ((sorted [0] + sorted [1]) / 2);
    fs.push_back (lens->MaxFocal);
    fs.push_back (lens->MaxFocal * 1.5f);
    as.push_back (a.front ());
    if (a.size () >= 2)
        as.push_back ((a [0] + a [1]) / 2);
    as.push_back (a.back () * 1.5f);
    as.push_back (0.5f);
    for (size_t i = 0; i < d.size () && i < 3; i++)
        ds.push_back (d [i]);
    if (d.size () >= 2)
        ds.push_back ((d [0] + d [1]) / 2);
    ds.push_back (1000);
    ds.push_back (0.25f);
    for (size_t i = 0; i < fs.size (); i++)
        for (size_t j = 0; j < as.size (); j++)
            for (size_t k = 0; k < ds.size (); k++)
                print_vignetting (lens, fs [i], as [j], ds [k]);
}

// The queries, one a line, tab-separated:
//   lens MAKER MODEL CROP                  the lens the lines after it ask about
//   auto                                   print_auto's settings
//   focal FOCAL                            print_focal
//   vignetting FOCAL APERTURE DISTANCE     print_vignetting
// each echoed with lensfun's answers after it.
static int interpolate (const char *folder, const char *extra, const char *queries)
{
    lfDatabase *db = load_with (folder, extra);
    FILE *in = fopen (queries, "r");
    if (!in)
    {
        fprintf (stderr, "cannot open %s\n", queries);
        return 1;
    }
    const lfLens *lens = NULL;
    char buffer [4096];
    while (fgets (buffer, sizeof (buffer), in))
    {
        std::string line = buffer;
        if (!line.empty () && line [line.size () - 1] == '\n')
            line.erase (line.size () - 1);
        if (line.empty () || line [0] == '#')
            continue;
        std::vector<std::string> f = split_tabs (line);
        if (f [0] == "lens" && f.size () == 4)
        {
            lens = find_lens (db, f);
            printf ("%s\n", line.c_str ());
        }
        else if (lens && f [0] == "auto" && f.size () == 1)
            print_auto (lens);
        else if (lens && f [0] == "focal" && f.size () == 2)
            print_focal (lens, strtof (f [1].c_str (), NULL));
        else if (lens && f [0] == "vignetting" && f.size () == 4)
            print_vignetting (lens, strtof (f [1].c_str (), NULL), strtof (f [2].c_str (), NULL),
                              strtof (f [3].c_str (), NULL));
        else
        {
            fprintf (stderr, "not a query: %s\n", line.c_str ());
            return 1;
        }
    }
    fclose (in);
    delete db;
    return 0;
}

struct Named
{
    void *function;
    const char *name;
};

#define COORD(name) { (void *)&lfModifier::name, #name }
#define COLOR(name) \
    { (void *)(lfModifyColorFunc)(void (*)(void *, float, float, lf_f32 *, int, int)) \
      &lfModifier::name<lf_f32>, #name }

// Every map Initialize can add with LF_PF_F32 on a machine without SSE, by its function.
static const Named maps_named [] = {
    COORD (ModifyCoord_Scale),
    COORD (ModifyCoord_Dist_Poly3), COORD (ModifyCoord_UnDist_Poly3),
    COORD (ModifyCoord_Dist_Poly5), COORD (ModifyCoord_UnDist_Poly5),
    COORD (ModifyCoord_Dist_PTLens), COORD (ModifyCoord_UnDist_PTLens),
    COORD (ModifyCoord_Geom_FishEye_Rect), COORD (ModifyCoord_Geom_Panoramic_Rect),
    COORD (ModifyCoord_Geom_ERect_Rect), COORD (ModifyCoord_Geom_Rect_FishEye),
    COORD (ModifyCoord_Geom_Panoramic_FishEye), COORD (ModifyCoord_Geom_ERect_FishEye),
    COORD (ModifyCoord_Geom_Rect_Panoramic), COORD (ModifyCoord_Geom_FishEye_Panoramic),
    COORD (ModifyCoord_Geom_ERect_Panoramic), COORD (ModifyCoord_Geom_Rect_ERect),
    COORD (ModifyCoord_Geom_FishEye_ERect), COORD (ModifyCoord_Geom_Panoramic_ERect),
    COORD (ModifyCoord_Geom_Orthographic_ERect), COORD (ModifyCoord_Geom_ERect_Orthographic),
    COORD (ModifyCoord_Geom_Stereographic_ERect), COORD (ModifyCoord_Geom_ERect_Stereographic),
    COORD (ModifyCoord_Geom_Equisolid_ERect), COORD (ModifyCoord_Geom_ERect_Equisolid),
    COORD (ModifyCoord_Geom_Thoby_ERect), COORD (ModifyCoord_Geom_ERect_Thoby),
    COORD (ModifyCoord_TCA_Linear), COORD (ModifyCoord_UnTCA_Linear),
    COORD (ModifyCoord_TCA_Poly3), COORD (ModifyCoord_UnTCA_Poly3),
    COLOR (ModifyColor_Vignetting_PA), COLOR (ModifyColor_DeVignetting_PA),
};

static const char *map_name (void *function)
{
    for (size_t i = 0; i < sizeof (maps_named) / sizeof (maps_named [0]); i++)
        if (maps_named [i].function == function)
            return maps_named [i].name;
    return "?";
}

// One callback list: KIND PRIORITY NAME DATA..., its data as floats.
template<typename T> static void print_callbacks (const char *kind, void *list)
{
    GPtrArray *array = (GPtrArray *)list;
    for (unsigned i = 0; i < array->len; i++)
    {
        T *d = (T *)g_ptr_array_index (array, i);
        printf ("%s\t%d\t%s", kind, d->priority, map_name ((void *)d->callback));
        for (size_t k = 0; k < d->data_size / sizeof (float); k++)
            put (((float *)d->data) [k]);
        printf ("\n");
    }
}

// The points a modifier is asked at along one axis of SIZE pixels: SAMPLES 7 is outside
// before it, the first pixel, half a pixel in, a third, the centre, the last pixel and
// outside after it; 3 is the first, the centre and outside after.
static std::vector<float> samples (int size, int count)
{
    float s = float (size);
    std::vector<float> at;
    if (count == 7)
    {
        float all [] = { -s / 4, 0, 0.5f, s / 3, (s - 1) / 2, s - 1, s * 5 / 4 };
        at.assign (all, all + 7);
    }
    else
    {
        float few [] = { 0, (s - 1) / 2, s * 5 / 4 };
        at.assign (few, few + 3);
    }
    return at;
}

// One modifier, lfModifier (lens, CROP, W, H) initialised with the rest:
//   constants Width Height CenterX CenterY NormScale NormUnScale NormalizedInMillimeters
//             AspectRatioCorrection MaxX MaxY
//   done FLAGS REALFOCAL           what Initialize added; GetRealFocalLength (lens, FOCAL)
//   coord|subpixel|colour PRIORITY NAME DATA...    each callback list in its order
//   autoscale SCALE                GetAutoScale (REVERSE)
//   pixel X Y RX RY GX GY BX BY    ApplySubpixelGeometryDistortion (X, Y, 1, 1), or
//                                  "pixel X Y -" where it returns false
//   factor X Y R G B               ApplyColorModification on a pixel of 0.5, doubled, as
//                                  darktable 5.8.0 asks for its factors, or "factor X Y -"
static void print_modifier (const lfLens *lens, const std::vector<std::string> &f)
{
    float crop = strtof (f [1].c_str (), NULL);
    int width = atoi (f [2].c_str ()), height = atoi (f [3].c_str ());
    float focal = strtof (f [4].c_str (), NULL);
    lfModifier *mod = new lfModifier (lens, crop, width, height);
    int done = mod->Initialize (
        lens, LF_PF_F32, focal, strtof (f [5].c_str (), NULL), strtof (f [6].c_str (), NULL),
        strtof (f [7].c_str (), NULL), lfLensType (atoi (f [8].c_str ())),
        atoi (f [9].c_str ()), atoi (f [10].c_str ()) != 0);
    printf ("constants\t%d\t%d", mod->Width, mod->Height);
    put (mod->CenterX);
    put (mod->CenterY);
    put (mod->NormScale);
    put (mod->NormUnScale);
    put (mod->NormalizedInMillimeters);
    put (mod->AspectRatioCorrection);
    put (mod->MaxX);
    put (mod->MaxY);
    printf ("\ndone\t%d", done);
    put (mod->GetRealFocalLength (lens, focal));
    printf ("\n");
    print_callbacks<lfCoordCallbackData> ("coord", mod->CoordCallbacks);
    print_callbacks<lfSubpixelCallbackData> ("subpixel", mod->SubpixelCallbacks);
    print_callbacks<lfColorCallbackData> ("colour", mod->ColorCallbacks);
    printf ("autoscale");
    put (mod->GetAutoScale (atoi (f [10].c_str ()) != 0));
    printf ("\n");

    int count = atoi (f [11].c_str ());
    std::vector<float> xs = samples (width, count), ys = samples (height, count);
    for (size_t j = 0; j < ys.size (); j++)
        for (size_t i = 0; i < xs.size (); i++)
        {
            float res [6];
            printf ("pixel");
            put (xs [i]);
            put (ys [j]);
            if (mod->ApplySubpixelGeometryDistortion (xs [i], ys [j], 1, 1, res))
                for (int k = 0; k < 6; k++)
                    put (res [k]);
            else
                printf ("\t-");
            printf ("\nfactor");
            put (xs [i]);
            put (ys [j]);
            float rgb [4] = { 0.5f, 0.5f, 0.5f, 0.5f };
            if (mod->ApplyColorModification (rgb, xs [i], ys [j], 1, 1,
                                             LF_CR_4 (RED, GREEN, BLUE, UNKNOWN), 4))
                for (int k = 0; k < 3; k++)
                    put (rgb [k] * 2.0f);
            else
                printf ("\t-");
            printf ("\n");
        }
    delete mod;
}

// The queries, one a line, tab-separated:
//   lens MAKER MODEL CROP          the lens the lines after it ask about
//   modifier CROP W H FOCAL APERTURE DISTANCE SCALE TARGET FLAGS REVERSE SAMPLES
//                                  print_modifier; TARGET a lfLensType, FLAGS lensfun's
//                                  LF_MODIFY_* bits, REVERSE 0 or 1, SAMPLES 7 or 3
// each echoed with lensfun's answers after it.
static int modifier (const char *folder, const char *extra, const char *queries)
{
    lfDatabase *db = load_with (folder, extra);
    FILE *in = fopen (queries, "r");
    if (!in)
    {
        fprintf (stderr, "cannot open %s\n", queries);
        return 1;
    }
    const lfLens *lens = NULL;
    char buffer [4096];
    while (fgets (buffer, sizeof (buffer), in))
    {
        std::string line = buffer;
        if (!line.empty () && line [line.size () - 1] == '\n')
            line.erase (line.size () - 1);
        if (line.empty () || line [0] == '#')
            continue;
        std::vector<std::string> f = split_tabs (line);
        printf ("%s\n", line.c_str ());
        if (f [0] == "lens" && f.size () == 4)
            lens = find_lens (db, f);
        else if (lens && f [0] == "modifier" && f.size () == 12)
            print_modifier (lens, f);
        else
        {
            fprintf (stderr, "not a query: %s\n", line.c_str ());
            return 1;
        }
    }
    fclose (in);
    delete db;
    return 0;
}

// The floats next to VALUE, COUNT on each side, VALUE among them.
static std::vector<float> around (float value, int count)
{
    std::vector<float> at (1, value);
    float below = value, above = value;
    for (int i = 0; i < count; i++)
    {
        below = nextafterf (below, -FLT_MAX);
        above = nextafterf (above, FLT_MAX);
        at.push_back (below);
        at.push_back (above);
    }
    return at;
}

// The points every projection is asked at, for a DIST: a grid of multiples of DIST, the
// stand-ins, and each map's edges, where its arithmetic changes branch or leaves its domain,
// a few floats on each side.
static std::vector<std::pair<float, float> > projection_points (const char *name, float dist)
{
    std::vector<std::pair<float, float> > points;
    const float grid [] = { -3, -1, -0.5f, -0.1f, 0, 0.2f, 0.9f, 1.3f, 2.5f };
    for (int j = 0; j < 9; j++)
        for (int i = 0; i < 9; i++)
            points.push_back (std::make_pair (grid [i] * dist, grid [j] * dist));
    const float big = 1.6e16f;
    points.push_back (std::make_pair (big, 0.0f));
    points.push_back (std::make_pair (0.0f, -big));
    points.push_back (std::make_pair (big, big));
    points.push_back (std::make_pair (-big, 3.0f));

    std::vector<float> edges;
    std::string n = name;
    if (n == "ModifyCoord_Geom_Orthographic_ERect")
        edges.push_back (dist);
    if (n == "ModifyCoord_Geom_Equisolid_ERect")
        edges.push_back (2 * dist);
    if (n == "ModifyCoord_Geom_Thoby_ERect")
        edges.push_back (1.47f * dist);
    if (n == "ModifyCoord_Geom_FishEye_Rect")
        edges.push_back (float (M_PI / 2) * dist);
    for (size_t e = 0; e < edges.size (); e++)
    {
        std::vector<float> at = around (edges [e], 4);
        for (size_t i = 0; i < at.size (); i++)
        {
            points.push_back (std::make_pair (at [i], 0.0f));
            points.push_back (std::make_pair (0.0f, -at [i]));
        }
    }
    if (n.find ("_ERect_") != std::string::npos && n.compare (0, 22, "ModifyCoord_Geom_ERect") == 0)
    {
        // An equirectangular point's polar angle near 0 and π, where it folds, and its
        // longitude near ±π, where the stereographic map's divisor is 0.
        std::vector<float> lat = around (float (M_PI / 2) * dist, 2);
        std::vector<float> lon = around (float (M_PI) * dist, 2);
        for (size_t i = 0; i < lat.size (); i++)
        {
            points.push_back (std::make_pair (0.3f * dist, lat [i]));
            points.push_back (std::make_pair (0.3f * dist, -lat [i]));
        }
        for (size_t i = 0; i < lon.size (); i++)
        {
            points.push_back (std::make_pair (lon [i], 0.0f));
            points.push_back (std::make_pair (-lon [i], 0.0f));
            points.push_back (std::make_pair (lon [i], 1e-5f * dist));
            points.push_back (std::make_pair (0.0f, lon [i]));
        }
    }
    return points;
}

static void print_header (const char *name, const float *data, int count)
{
    printf ("map\t%s", name);
    for (int i = 0; i < count; i++)
        put (data [i]);
    printf ("\n");
}

// A coordinate map's function at each point: "= X Y OX OY".
static void print_coord (lfModifyCoordFunc function, const char *name, float *data, int count,
                         const std::vector<std::pair<float, float> > &points)
{
    print_header (name, data, count);
    for (size_t i = 0; i < points.size (); i++)
    {
        float io [2] = { points [i].first, points [i].second };
        printf ("=");
        put (io [0]);
        put (io [1]);
        function (data, io, 1);
        put (io [0]);
        put (io [1]);
        printf ("\n");
    }
}

// The radii the distortion and TCA maps are asked at, in three directions.
static std::vector<std::pair<float, float> > radial_points ()
{
    std::vector<std::pair<float, float> > points;
    const float radii [] = { 0, 0.1f, 0.5f, 1, 1.5f, 2.5f, 4, 8 };
    const float directions [][2] = { { 1, 0 }, { 0.6f, 0.8f }, { -0.28f, 0.96f } };
    for (int d = 0; d < 3; d++)
        for (int r = 0; r < 8; r++)
            points.push_back (std::make_pair (radii [r] * directions [d][0],
                                              radii [r] * directions [d][1]));
    return points;
}

// Every map's function, called as lensfun calls it, on a table of points:
//   map NAME DATA...       the function and the floats it is given
//   = X Y OX OY            a coordinate map at a point
//   = RX RY GX GY BX BY ORX ORY OGX OGY OBX OBY    a subpixel map at a pixel's positions
//   = X Y M                a colour map at a point, its multiplier on a pixel of 0.5,
//                          doubled
// The projections at three focal lengths in the first coordinate system, dist and its
// inverse as AddCoordCallbackGeometry computes them; distortion, TCA and vignetting at
// moderate and strong terms.
static int maps ()
{
    for (size_t m = 0; m < sizeof (maps_named) / sizeof (maps_named [0]); m++)
    {
        const char *name = maps_named [m].name;
        if (strncmp (name, "ModifyCoord_Geom_", 17) != 0)
            continue;
        const float dists [] = { 0.7f, 1.3f, 8.7f };
        for (int d = 0; d < 3; d++)
        {
            float data [2] = { dists [d], float (1.0 / dists [d]) };
            print_coord ((lfModifyCoordFunc)maps_named [m].function, name, data, 2,
                         projection_points (name, dists [d]));
        }
    }

    std::vector<std::pair<float, float> > radial = radial_points ();
    float scale [] = { 0.8f };
    print_coord (&lfModifier::ModifyCoord_Scale, "ModifyCoord_Scale", scale, 1, radial);
    const float poly3 [] = { -0.05f, 0.02f, -0.3f };
    for (int i = 0; i < 3; i++)
    {
        float k1 [1] = { poly3 [i] }, inv [1] = { float (1.0 / poly3 [i]) };
        print_coord (&lfModifier::ModifyCoord_Dist_Poly3, "ModifyCoord_Dist_Poly3", k1, 1, radial);
        print_coord (&lfModifier::ModifyCoord_UnDist_Poly3, "ModifyCoord_UnDist_Poly3", inv, 1,
                     radial);
    }
    float poly5 [][2] = { { -0.07f, 0.01f }, { 0.03f, -0.004f }, { -0.4f, 0.3f } };
    for (int i = 0; i < 3; i++)
    {
        print_coord (&lfModifier::ModifyCoord_Dist_Poly5, "ModifyCoord_Dist_Poly5", poly5 [i], 2,
                     radial);
        print_coord (&lfModifier::ModifyCoord_UnDist_Poly5, "ModifyCoord_UnDist_Poly5",
                     poly5 [i], 2, radial);
    }
    float ptlens [][3] = { { 0.01f, -0.03f, 0.005f }, { -0.1f, 0.3f, -0.4f },
                           { 0.09f, -0.35f, 0.42f } };
    for (int i = 0; i < 3; i++)
    {
        print_coord (&lfModifier::ModifyCoord_Dist_PTLens, "ModifyCoord_Dist_PTLens", ptlens [i],
                     3, radial);
        print_coord (&lfModifier::ModifyCoord_UnDist_PTLens, "ModifyCoord_UnDist_PTLens",
                     ptlens [i], 3, radial);
    }

    float linear [2] = { 1.0003f, 0.9996f };
    float unlinear [2] = { float (1.0 / linear [0]), float (1.0 / linear [1]) };
    float tca [][6] = { { 1.0002f, 0.9997f, 0, 0, -0.0001f, 0.0002f },
                        { 1.0001f, 0.9998f, 0.0003f, -0.0002f, -0.0001f, 0.0002f },
                        { 0.5f, 2.0f, 1.0f, -3.0f, 2.0f, -1.0f } };
    struct { lfSubpixelCoordFunc function; const char *name; float *data; int count; } subpixel [] = {
        { &lfModifier::ModifyCoord_TCA_Linear, "ModifyCoord_TCA_Linear", linear, 2 },
        { &lfModifier::ModifyCoord_UnTCA_Linear, "ModifyCoord_UnTCA_Linear", unlinear, 2 },
        { &lfModifier::ModifyCoord_TCA_Poly3, "ModifyCoord_TCA_Poly3", tca [0], 6 },
        { &lfModifier::ModifyCoord_UnTCA_Poly3, "ModifyCoord_UnTCA_Poly3", tca [0], 6 },
        { &lfModifier::ModifyCoord_TCA_Poly3, "ModifyCoord_TCA_Poly3", tca [1], 6 },
        { &lfModifier::ModifyCoord_UnTCA_Poly3, "ModifyCoord_UnTCA_Poly3", tca [1], 6 },
        { &lfModifier::ModifyCoord_TCA_Poly3, "ModifyCoord_TCA_Poly3", tca [2], 6 },
        { &lfModifier::ModifyCoord_UnTCA_Poly3, "ModifyCoord_UnTCA_Poly3", tca [2], 6 },
    };
    for (size_t s = 0; s < sizeof (subpixel) / sizeof (subpixel [0]); s++)
    {
        print_header (subpixel [s].name, subpixel [s].data, subpixel [s].count);
        for (size_t i = 0; i < radial.size (); i++)
        {
            float x = radial [i].first, y = radial [i].second;
            float io [6] = { x, y, x * 1.01f, y * 1.01f, x * 0.99f, y * 0.99f };
            printf ("=");
            for (int k = 0; k < 6; k++)
                put (io [k]);
            subpixel [s].function (subpixel [s].data, io, 1);
            for (int k = 0; k < 6; k++)
                put (io [k]);
            printf ("\n");
        }
    }

    float vignetting [][5] = { { -0.3f, 0.05f, -0.02f, 0.0007f, 0.5547f },
                               { -1.4f, 0.3f, -0.2f, 0.0005f, 0.5547f } };
    for (int v = 0; v < 2; v++)
        for (int reverse = 0; reverse < 2; reverse++)
        {
            const char *name =
                reverse ? "ModifyColor_Vignetting_PA" : "ModifyColor_DeVignetting_PA";
            print_header (name, vignetting [v], 5);
            for (size_t i = 0; i < radial.size (); i++)
            {
                float pixel [4] = { 0.5f, 0.5f, 0.5f, 0.5f };
                if (reverse)
                    lfModifier::ModifyColor_Vignetting_PA<lf_f32> (
                        vignetting [v], radial [i].first, radial [i].second, pixel,
                        LF_CR_4 (RED, GREEN, BLUE, UNKNOWN), 1);
                else
                    lfModifier::ModifyColor_DeVignetting_PA<lf_f32> (
                        vignetting [v], radial [i].first, radial [i].second, pixel,
                        LF_CR_4 (RED, GREEN, BLUE, UNKNOWN), 1);
                printf ("=");
                put (radial [i].first);
                put (radial [i].second);
                put (pixel [0] * 2.0f);
                printf ("\n");
            }
        }
    return 0;
}

// darktable 5.8.0's _lens_sanitize (lens.cc:3785): the name cut before the first " or " or
// " (", unless that is at its very start.
static std::string lens_sanitize (const std::string &lens)
{
    size_t found_or = lens.find (" or ");
    size_t found_parenthesis = lens.find (" (");
    size_t pos = std::min (found_or, found_parenthesis);
    if (pos == std::string::npos || pos == 0)
        return lens;
    return lens.substr (0, pos);
}

// darktable's dt_strlcpy_to_fixed into a char [128]: at most 127 bytes.
static std::string fixed (const std::string &text)
{
    return text.substr (0, std::min (text.size (), size_t (127)));
}

// darktable's DT_IOP_LENS_MODIFY_FLAG_* bits and the lensfun modifications they ask for,
// _modflags_to_lensfun_mods (lens.cc:360), which always asks for the geometry and the scale.
static int modflags_to_lensfun_mods (int modify_flags)
{
    int mods = LF_MODIFY_GEOMETRY | LF_MODIFY_SCALE;
    mods |= modify_flags & 4 ? LF_MODIFY_DISTORTION : 0;
    mods |= modify_flags & 2 ? LF_MODIFY_VIGNETTING : 0;
    mods |= modify_flags & 1 ? LF_MODIFY_TCA : 0;
    return mods;
}

// The defaults' lens on the camera reload_defaults finds, from the EXIF's name `lens` after
// _lens_sanitize (lens.cc:3816-3934): the name kept, or a fixed-lens camera's lens with the
// shortest model where the name finds none; returns the target geometry, the first lens's
// type, or rectilinear where none is found.
static int default_lens (lfDatabase *db, const lfCamera *camera, std::string &lens)
{
    int target = LF_RECTILINEAR;
    const lfLens **lenses = db->FindLenses (camera, NULL, lens.c_str (), 0);
    if (!lenses && islower ((unsigned char) camera->Mount [0]))
    {
        lens = "";
        lenses = db->FindLenses (camera, NULL, lens.c_str (), 0);
    }
    if (lenses)
    {
        int lens_i = 0;
        if (lens.empty () && islower ((unsigned char) camera->Mount [0]))
        {
            size_t min_model_len = SIZE_MAX;
            for (int i = 0; lenses [i]; i++)
                if (strlen (lenses [i]->Model) < min_model_len)
                {
                    min_model_len = strlen (lenses [i]->Model);
                    lens_i = i;
                }
            lens = fixed (lenses [lens_i]->Model);
        }
        target = lenses [lens_i]->Type;
        lf_free (lenses);
    }
    return target;
}

// darktable 5.8.0's reload_defaults (lens.cc:3816-3934) for the Lensfun method's fields, its
// lensfun calls as it makes them, on one photo's EXIF, with _get_autoscale_lf (lens.cc:1059)
// and _get_modifier (lens.cc:1012) in lensfun 0.3.4's branch. Prints, a line each:
//   camera SCORE MAKER MODEL VARIANT MOUNT CROP   FindCamerasExt's first, or "camera -"
//   lens NAME BYTES        the defaults' lens: the sanitized name, or a fixed lens's, and
//                          its length, which keeps an empty name's line from ending in a tab
//   target TYPE            darktable's dt_iop_lens_lenstype_t, lensfun's lfLensType
//   crop CROP              the camera's crop factor, or the EXIF's
//   flags FLAGS            darktable's modflag bits: 7 all, 6 distortion and vignetting
//   distance DISTANCE      the EXIF's, 1000 where it is 0
//   scale SCALE            the automatic scale, 1 without a lens
//   scaled_by MAKER MODEL CROP   the lens the automatic scale is computed for, or "-"
static void print_defaults (lfDatabase *db, const std::vector<std::string> &f)
{
    const std::string &maker = f [1], &model = f [2];
    std::string lens = fixed (lens_sanitize (f [3]));
    float focal = strtof (f [4].c_str (), NULL);
    float aperture = strtof (f [5].c_str (), NULL);
    float exif_distance = strtof (f [6].c_str (), NULL);
    float crop = strtof (f [7].c_str (), NULL);
    bool monochrome = atoi (f [8].c_str ()) != 0;
    int width = atoi (f [9].c_str ()), height = atoi (f [10].c_str ());

    int modify_flags = monochrome ? 6 : 7;
    float distance = exif_distance == 0.0f ? 1000.0f : exif_distance;
    int target = LF_RECTILINEAR;
    float scale = 1.0f;
    const lfLens *scaled_by = NULL;
    const lfCamera **cam = NULL;
    if (!maker.empty () || !model.empty ())
        cam = db->FindCamerasExt (maker.c_str (), model.c_str (), 0);
    if (cam)
    {
        const lfCamera *c = cam [0];
        printf ("camera\t%d\t%s\t%s\t%s\t%s\t%.9g\n", c->Score, escape (c->Maker).c_str (),
                escape (c->Model).c_str (), escape (c->Variant).c_str (),
                escape (c->Mount).c_str (), c->CropFactor);
        target = default_lens (db, cam [0], lens);
        crop = cam [0]->CropFactor;
        if (!lens.empty ())
        {
            const lfLens **list = db->FindLenses (cam [0], NULL, lens.c_str (), 0);
            if (list)
            {
                scaled_by = list [0];
                lfModifier *mod = new lfModifier (list [0], crop, width, height);
                mod->Initialize (list [0], LF_PF_F32, focal, aperture, distance, 1.0f,
                                 lfLensType (target),
                                 modflags_to_lensfun_mods (modify_flags) & LF_MODIFY_ALL, false);
                scale = mod->GetAutoScale (false);
                delete mod;
                printf ("scaled_by\t%s\t%s\t%.9g\n", escape (scaled_by->Maker).c_str (),
                        escape (scaled_by->Model).c_str (), scaled_by->CropFactor);
            }
            lf_free (list);
        }
        lf_free (cam);
    }
    else
        printf ("camera\t-\n");
    if (!scaled_by)
        printf ("scaled_by\t-\n");
    printf ("lens\t%s\t%zu\ntarget\t%d\ncrop", escape (lens.c_str ()).c_str (), lens.size (), target);
    put (crop);
    printf ("\nflags\t%d\ndistance", modify_flags);
    put (distance);
    printf ("\nscale");
    put (scale);
    printf ("\n");
}

// The queries, one a line, tab-separated, with lookup's escapes:
//   defaults MAKER MODEL LENS FOCAL APERTURE DISTANCE CROP MONOCHROME WIDTH HEIGHT
//     the EXIF's maker and model as written, its lens name, focal length, f-number, focus
//     distance and crop factor, 1 for a monochrome photo, and the full-resolution size
// each echoed with print_defaults' answers after it.
static int defaults (const char *folder, const char *queries)
{
    lfDatabase *db = load (folder);
    FILE *in = fopen (queries, "r");
    if (!in)
    {
        fprintf (stderr, "cannot open %s\n", queries);
        return 1;
    }
    char buffer [4096];
    while (fgets (buffer, sizeof (buffer), in))
    {
        std::string line = buffer;
        if (!line.empty () && line [line.size () - 1] == '\n')
            line.erase (line.size () - 1);
        if (line.empty () || line [0] == '#')
            continue;
        std::vector<std::string> f = split_tabs (line);
        for (size_t i = 1; i < f.size (); i++)
            f [i] = unescape (f [i]);
        printf ("%s\n", line.c_str ());
        if (f [0] == "defaults" && f.size () == 11)
            print_defaults (db, f);
        else
        {
            fprintf (stderr, "not a query: %s\n", line.c_str ());
            return 1;
        }
    }
    fclose (in);
    delete db;
    return 0;
}

// darktable 5.8.0's _parse_model (lens.cc): the text after its leading white space, at
// most 199 bytes.
static std::string parse_model (const std::string &text)
{
    size_t start = 0;
    while (start < text.size () && isspace ((unsigned char) text [start]))
        start++;
    return text.substr (start, 199);
}

// The first camera FindCamerasExt (NULL, model, 0) finds, as darktable's gui_update and
// _commit_params_lf search the stored camera, or none for an empty one.
static const lfCamera *stored_camera (lfDatabase *db, const std::string &model)
{
    if (model.empty ())
        return NULL;
    const lfCamera **cameras = db->FindCamerasExt (NULL, model.c_str (), 0);
    const lfCamera *first = cameras ? cameras [0] : NULL;
    lf_free (cameras);
    return first;
}

// A camera of a list: KEY MAKER MODEL VARIANT MOUNT CROP.
static void print_camera_choices (const char *key, const lfCamera *const *cameras)
{
    for (int i = 0; cameras && cameras [i]; i++)
    {
        const lfCamera *c = cameras [i];
        printf ("%s\t%s\t%s\t%s\t%s\t%.9g\n", key, escape (c->Maker).c_str (),
                escape (c->Model).c_str (), escape (c->Variant).c_str (),
                escape (c->Mount).c_str (), c->CropFactor);
    }
}

// A lens of a list: KEY MAKER MODEL MOUNTS MINF MAXF MINA MAXA CROP TYPE, its mounts joined
// by ", " as _lens_set's tooltip joins them.
static void print_lens_choices (const char *key, const lfLens *const *lenses)
{
    for (int i = 0; lenses && lenses [i]; i++)
    {
        const lfLens *l = lenses [i];
        std::string mounts;
        for (int m = 0; l->Mounts && l->Mounts [m]; m++)
            mounts += (m > 0 ? ", " : "") + std::string (l->Mounts [m]);
        printf ("%s\t%s\t%s\t%s\t%.9g\t%.9g\t%.9g\t%.9g\t%.9g\t%d\n", key,
                escape (l->Maker).c_str (), escape (l->Model).c_str (),
                escape (mounts.c_str ()).c_str (), l->MinFocal, l->MaxFocal, l->MinAperture,
                l->MaxAperture, l->CropFactor, l->Type);
    }
}

// The camera and lens lists darktable 5.8.0's GUI shows, and what a choice writes, its
// lensfun calls as it makes them (lens.cc, _camera_autosearch_clicked,
// _camera_menusearch_clicked, _lens_autosearch_clicked, _lens_menusearch_clicked,
// _camera_set, _lens_set, _lens_menu_select), as the Lensfun method's text_choices and
// text_chosen restate them (decision 171). A query a line, tab-separated, with lookup's
// escapes, each echoed with its answers after it, the empty fields at a line's end left out:
//   cameras MODEL TYPED    the photo's model: "match" each camera FindCamerasExt (NULL, model,
//                          0) finds, after dt_strlcpy_to_fixed and _parse_model, none for an
//                          empty one; with TYPED, "all" each camera it finds for TYPED
//   every_camera           "all" each camera GetCameras gives, in its order
//   lenses MAKER MODEL LENS CAMERA TYPED
//                          the photo's EXIF and the stored camera: "match" each lens
//                          FindLenses (camera, NULL, default lens, LF_SEARCH_SORT_AND_UNIQUIFY)
//                          finds, the camera the stored one's first, the default lens
//                          reload_defaults', none for an empty one; "all" each lens it finds
//                          with no name, or with TYPED, on every mount, with no camera
//   chosen_camera CAMERA   "crop" the stored camera's crop factor, or "-" where none is found
//   chosen_lens CAMERA LENS CROP FOCAL APERTURE DISTANCE WIDTH HEIGHT
//                          the first lens FindLenses (camera, NULL, LENS, 0) finds: "focal"
//                          its focal length for a prime, else "-"; "scale" the automatic scale
//                          with every correction, rectilinear, in correct mode, at the focal
//                          length written, else "-" where no lens is found
// darktable's find camera passes a maker it leaves unset (_camera_autosearch_clicked's
// `make`); these search by the model alone, as the render does.
static void print_choices (lfDatabase *db, const std::vector<std::string> &f)
{
    if (f [0] == "cameras")
    {
        std::string model = parse_model (fixed (f [1]));
        if (!model.empty ())
        {
            const lfCamera **cameras = db->FindCamerasExt (NULL, model.c_str (), 0);
            print_camera_choices ("match", cameras);
            lf_free (cameras);
        }
        std::string typed = parse_model (f [2]);
        if (!typed.empty ())
        {
            const lfCamera **cameras = db->FindCamerasExt (NULL, typed.c_str (), 0);
            print_camera_choices ("all", cameras);
            lf_free (cameras);
        }
    }
    else if (f [0] == "every_camera")
        print_camera_choices ("all", db->GetCameras ());
    else if (f [0] == "lenses")
    {
        const std::string &maker = f [1], &model = f [2];
        std::string lens = fixed (lens_sanitize (f [3]));
        const lfCamera **cam = NULL;
        if (!maker.empty () || !model.empty ())
            cam = db->FindCamerasExt (maker.c_str (), model.c_str (), 0);
        if (cam)
            default_lens (db, cam [0], lens);
        lf_free (cam);
        const lfCamera *camera = stored_camera (db, f [4]);
        std::string name = parse_model (lens);
        if (!name.empty ())
        {
            const lfLens **lenses =
                db->FindLenses (camera, NULL, name.c_str (), LF_SEARCH_SORT_AND_UNIQUIFY);
            print_lens_choices ("match", lenses);
            lf_free (lenses);
        }
        std::string typed = parse_model (f [5]);
        const lfLens **lenses =
            typed.empty ()
                ? db->FindLenses (camera, NULL, NULL, LF_SEARCH_SORT_AND_UNIQUIFY)
                : db->FindLenses (NULL, NULL, typed.c_str (), LF_SEARCH_SORT_AND_UNIQUIFY);
        print_lens_choices ("all", lenses);
        lf_free (lenses);
    }
    else if (f [0] == "chosen_camera")
    {
        const lfCamera *camera = stored_camera (db, f [1]);
        if (camera)
            printf ("crop\t%.9g\n", camera->CropFactor);
        else
            printf ("crop\t-\n");
    }
    else if (f [0] == "chosen_lens")
    {
        const lfCamera *camera = stored_camera (db, f [1]);
        const std::string &lens = f [2];
        float crop = strtof (f [3].c_str (), NULL);
        float focal = strtof (f [4].c_str (), NULL);
        float aperture = strtof (f [5].c_str (), NULL);
        float distance = strtof (f [6].c_str (), NULL);
        int width = atoi (f [7].c_str ()), height = atoi (f [8].c_str ());
        const lfLens **list =
            lens.empty () ? NULL : db->FindLenses (camera, NULL, lens.c_str (), 0);
        if (!list)
        {
            printf ("focal\t-\nscale\t-\n");
            return;
        }
        if (list [0]->MinFocal >= list [0]->MaxFocal)
        {
            focal = list [0]->MinFocal;
            printf ("focal");
            put (focal);
            printf ("\n");
        }
        else
            printf ("focal\t-\n");
        lfModifier *mod = new lfModifier (list [0], crop, width, height);
        mod->Initialize (list [0], LF_PF_F32, focal, aperture, distance, 1.0f, LF_RECTILINEAR,
                         modflags_to_lensfun_mods (7) & LF_MODIFY_ALL, false);
        printf ("scale");
        put (mod->GetAutoScale (false));
        printf ("\n");
        delete mod;
        lf_free (list);
    }
}

static int choices (const char *folder, const char *queries)
{
    lfDatabase *db = load (folder);
    FILE *in = fopen (queries, "r");
    if (!in)
    {
        fprintf (stderr, "cannot open %s\n", queries);
        return 1;
    }
    char buffer [4096];
    while (fgets (buffer, sizeof (buffer), in))
    {
        std::string line = buffer;
        if (!line.empty () && line [line.size () - 1] == '\n')
            line.erase (line.size () - 1);
        if (line.empty () || line [0] == '#')
            continue;
        std::vector<std::string> f = split_tabs (line);
        for (size_t i = 1; i < f.size (); i++)
            f [i] = unescape (f [i]);
        printf ("%s\n", line.c_str ());
        size_t fields = f [0] == "cameras"         ? 3
                        : f [0] == "every_camera"  ? 1
                        : f [0] == "lenses"        ? 6
                        : f [0] == "chosen_camera" ? 2
                        : f [0] == "chosen_lens"   ? 9
                                                   : 0;
        // A line ends in no white space, so the empty fields at its end are left out.
        if (f.size () < fields)
            f.resize (fields);
        if (fields == 0 || f.size () != fields)
        {
            fprintf (stderr, "not a query: %s\n", line.c_str ());
            return 1;
        }
        print_choices (db, f);
    }
    fclose (in);
    delete db;
    return 0;
}

// The fixture's first lines: what wrote it, with which lensfun and GLib, and what its
// lines hold.
static void header (int argc, char **argv, const char *holds)
{
    printf ("# Written by tools/lensfun-dump/ (its README there): lensfun-dump");
    for (int i = 1; i < argc; i++)
        printf (" %s", argv [i]);
    printf ("\n# with lensfun %d.%d.%d and GLib %u.%u.%u. %s\n", LF_VERSION_MAJOR,
            LF_VERSION_MINOR, LF_VERSION_MICRO, glib_major_version, glib_minor_version,
            glib_micro_version, holds);
}

int main (int argc, char **argv)
{
    if (argc == 4 && !strcmp (argv [1], "lookup"))
        header (argc, argv, "Each query, then lensfun's answers, as lensfun-dump.cpp says.");
    else if (argc == 3 && !strcmp (argv [1], "names"))
        header (argc, argv, "Each lens's model alone through GuessParameters: MINF MAXF MINA MODEL.");
    else if (argc == 2 && !strcmp (argv [1], "unicode"))
        header (argc, argv, "Code points GLib changes or reads as space: CP LOWER FOLD SPACE.");
    else if (argc == 5 && !strcmp (argv [1], "interpolate"))
        header (argc, argv, "Each query, then lensfun's answers, as lensfun-dump.cpp says.");
    else if (argc == 5 && !strcmp (argv [1], "modifier"))
        header (argc, argv, "Each query, then lensfun's answers, as lensfun-dump.cpp says.");
    else if (argc == 2 && !strcmp (argv [1], "maps"))
        header (argc, argv, "Each map's function at each point, as lensfun-dump.cpp says.");
    else if (argc == 4 && !strcmp (argv [1], "defaults"))
        header (argc, argv, "Each query, then lensfun's answers, as lensfun-dump.cpp says.");
    else if (argc == 4 && !strcmp (argv [1], "choices"))
        header (argc, argv, "Each query, then lensfun's answers, as lensfun-dump.cpp says.");

    if (argc == 4 && !strcmp (argv [1], "lookup"))
        return lookup (argv [2], argv [3]);
    if (argc == 3 && !strcmp (argv [1], "names"))
        return names (argv [2]);
    if (argc == 2 && !strcmp (argv [1], "unicode"))
        return unicode ();
    if (argc == 5 && !strcmp (argv [1], "interpolate"))
        return interpolate (argv [2], argv [3], argv [4]);
    if (argc == 5 && !strcmp (argv [1], "modifier"))
        return modifier (argv [2], argv [3], argv [4]);
    if (argc == 2 && !strcmp (argv [1], "maps"))
        return maps ();
    if (argc == 4 && !strcmp (argv [1], "defaults"))
        return defaults (argv [2], argv [3]);
    if (argc == 4 && !strcmp (argv [1], "choices"))
        return choices (argv [2], argv [3]);
    fprintf (stderr,
             "usage: lensfun-dump lookup DATA_DIR QUERIES\n"
             "       lensfun-dump names DATA_DIR\n"
             "       lensfun-dump unicode\n"
             "       lensfun-dump interpolate DATA_DIR EXTRA QUERIES\n"
             "       lensfun-dump modifier DATA_DIR EXTRA QUERIES\n"
             "       lensfun-dump maps\n"
             "       lensfun-dump defaults DATA_DIR QUERIES\n"
             "       lensfun-dump choices DATA_DIR QUERIES\n");
    return 2;
}
