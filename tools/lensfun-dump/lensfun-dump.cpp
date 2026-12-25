// Apertrust, a free, non-destructive, cross-platform raw photo editor
// Copyright (C) 2026  Apertrust developers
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
//
// DATA_DIR is a folder of lensfun's XML files, read in name order, each with
// lfDatabase::Load (filename), so no system database or update folder is read.

#include <lensfun.h>

#include <glib.h>

#include <algorithm>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

#include <dirent.h>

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

    if (argc == 4 && !strcmp (argv [1], "lookup"))
        return lookup (argv [2], argv [3]);
    if (argc == 3 && !strcmp (argv [1], "names"))
        return names (argv [2]);
    if (argc == 2 && !strcmp (argv [1], "unicode"))
        return unicode ();
    fprintf (stderr,
             "usage: lensfun-dump lookup DATA_DIR QUERIES\n"
             "       lensfun-dump names DATA_DIR\n"
             "       lensfun-dump unicode\n");
    return 2;
}
