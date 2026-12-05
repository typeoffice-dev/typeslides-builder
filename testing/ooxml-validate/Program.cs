// Validates every .pptx under a directory against the ECMA-376 schemas and
// the OPC package rules, through the Open XML SDK's validator.
//
// Usage: dotnet run --project testing/ooxml-validate -c Release -- <fixtures-dir> [deck.pptx ...]
//
// With only the directory, every .pptx under it is checked. A deck named in
// <fixtures-dir>/invalid-packages.json with "schema" among its checks is
// expected to fail; it is reported when it passes, so the list cannot keep
// an entry the fixture no longer needs. Extra arguments are decks checked
// on their own (a writer's output, a regenerated fixture) with no list.
// Exit status 0 only when nothing unexpected was found.
//
// Usage: dotnet run --project testing/ooxml-validate -c Release -- --written <deck-list.txt> <written-dir>
//
// Checks what a writer added: every deck in the list was read and written back
// into <written-dir> under its path with '/' replaced by "__". A written deck
// fails when it carries an error its original does not; an error the original
// already had is the input's, and reading it back unchanged is correct. In a Strict package the
// percentage strings the Strict schemas require ("75%") are not counted: the SDK reads the Strict
// namespaces with the transitional integer types.
//
// Usage: dotnet run --project testing/ooxml-validate -c Release -- --part-types
//
// Prints every part class the SDK defines with its relationship type and content
// type, the source for the relationship tables a writer keeps.

using System.IO.Compression;
using System.Reflection;
using System.Text.Json;
using System.Text.RegularExpressions;
using DocumentFormat.OpenXml;
using DocumentFormat.OpenXml.Packaging;
using DocumentFormat.OpenXml.Validation;

if (args.Length < 1)
{
    Console.Error.WriteLine("usage: ooxml-validate <fixtures-dir> [deck.pptx ...]");
    return 2;
}

if (args[0] == "--part-types")
{
    // The concrete part classes live in the main assembly; OpenXmlPart is in the framework.
    var partTypes = typeof(PresentationPart).Assembly.GetTypes()
        .Where(t => t.IsSubclassOf(typeof(OpenXmlPart)) && !t.IsAbstract
            && t.GetConstructor(BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic, Type.EmptyTypes) is not null)
        .OrderBy(t => t.Name, StringComparer.Ordinal);
    foreach (var t in partTypes)
    {
        if (Activator.CreateInstance(t, nonPublic: true) is not OpenXmlPart part)
        {
            continue;
        }
        string contentType;
        try
        {
            contentType = part.ContentType;
        }
        catch (InvalidOperationException)
        {
            contentType = "(by extension)";
        }
        Console.WriteLine($"{t.Name}\t{part.RelationshipType}\t{contentType}");
    }
    return 0;
}

if (args[0] == "--written")
{
    if (args.Length != 3)
    {
        Console.Error.WriteLine("usage: ooxml-validate --written <deck-list.txt> <written-dir>");
        return 2;
    }
    return CheckWritten(args[1], args[2]);
}

var root = Path.GetFullPath(args[0]);
var expected = ExpectedFailures(Path.Combine(root, "invalid-packages.json"));
var decks = args.Length > 1
    ? args.Skip(1).Select(Path.GetFullPath).ToList()
    : Directory.EnumerateFiles(root, "*.pptx", SearchOption.AllDirectories).OrderBy(p => p, StringComparer.Ordinal).ToList();

var failures = 0;
foreach (var deck in decks)
{
    var name = Path.GetRelativePath(root, deck).Replace('\\', '/');
    var errors = Errors(deck);
    var listed = args.Length == 1 && expected.Contains(name);
    if (errors.Count > 0 && !listed)
    {
        failures++;
        Console.WriteLine($"FAIL {name}: {errors.Count} error(s)");
        foreach (var error in errors.Take(10))
        {
            Console.WriteLine($"  {error}");
        }
    }
    else if (errors.Count == 0 && listed)
    {
        failures++;
        Console.WriteLine($"FAIL {name}: listed as refused by the schema in invalid-packages.json and now valid");
    }
}
if (args.Length == 1)
{
    foreach (var name in expected.Where(n => !File.Exists(Path.Combine(root, n))))
    {
        failures++;
        Console.WriteLine($"FAIL {name}: listed in invalid-packages.json and is not a fixture");
    }
}
Console.WriteLine($"{decks.Count} package(s) checked, {failures} unexpected");
return failures == 0 ? 0 : 1;

static int CheckWritten(string listPath, string writtenDir)
{
    var originals = File.ReadAllLines(listPath).Select(l => l.Trim()).Where(l => l.Length > 0).ToList();
    var added = 0;
    foreach (var original in originals)
    {
        var written = Path.Combine(writtenDir, original.Replace('\\', '/').Replace("/", "__"));
        if (!File.Exists(written))
        {
            added++;
            Console.WriteLine($"FAIL {original}: no written deck at {written}");
            continue;
        }
        var before = Errors(original).GroupBy(e => e).ToDictionary(g => g.Key, g => g.Count());
        var extra = new List<string>();
        foreach (var error in Errors(written))
        {
            if (before.TryGetValue(error, out var n) && n > 0)
            {
                before[error] = n - 1;
            }
            else
            {
                extra.Add(error);
            }
        }
        // The SDK reads a Strict package with the transitional types, which hold a percentage as an
        // integer, so it cannot judge the percentage strings ("75%") the Strict schemas require
        // (ST_Percentage is a string with a percent sign there): those errors are no finding.
        if (IsStrict(written))
        {
            var states = extra.Count(IsStrictPercentage);
            if (states > 0)
            {
                Console.WriteLine($"note {original}: {states} percentage string(s) of a Strict package the SDK reads as integers, not counted");
            }
            extra = extra.Where(e => !IsStrictPercentage(e)).ToList();
        }
        if (extra.Count > 0)
        {
            added++;
            Console.WriteLine($"FAIL {original}: {extra.Count} error(s) the original does not have");
            foreach (var error in extra.Take(10))
            {
                Console.WriteLine($"  {error}");
            }
        }
    }
    Console.WriteLine($"{originals.Count} written package(s) checked, {added} with added errors");
    return added == 0 ? 0 : 1;
}

static bool IsStrictPercentage(string error) =>
    Regex.IsMatch(
        error,
        @"The attribute '[^']+' has invalid value '-?[0-9]+(\.[0-9]+)?%'\. The string '[^']*' is not a valid '[A-Za-z0-9]+' value\.?$",
        RegexOptions.CultureInvariant);

static bool IsStrict(string path)
{
    using var zip = ZipFile.OpenRead(path);
    var presentation = zip.GetEntry("ppt/presentation.xml");
    if (presentation == null)
    {
        return false;
    }
    using var reader = new StreamReader(presentation.Open());
    return reader.ReadToEnd().Contains("http://purl.oclc.org/ooxml/", StringComparison.Ordinal);
}

static List<string> Errors(string path)
{
    try
    {
        using var document = PresentationDocument.Open(path, false);
        var validator = new OpenXmlValidator(FileFormatVersions.Microsoft365);
        var errors = validator.Validate(document)
            .Select(e => $"{e.Part?.Uri} {e.Path?.XPath}: {e.Description}")
            .ToList();
        // An embedded workbook (a chart's data) is a package of its own: validate it as
        // a spreadsheet.
        using var zip = ZipFile.OpenRead(path);
        foreach (var entry in zip.Entries.Where(e => e.FullName.EndsWith(".xlsx", StringComparison.OrdinalIgnoreCase)).OrderBy(e => e.FullName, StringComparer.Ordinal))
        {
            using var stream = new MemoryStream();
            using (var source = entry.Open())
            {
                source.CopyTo(stream);
            }
            stream.Position = 0;
            try
            {
                using var workbook = SpreadsheetDocument.Open(stream, false);
                errors.AddRange(validator.Validate(workbook).Select(e => $"/{entry.FullName}{e.Part?.Uri} {e.Path?.XPath}: {e.Description}"));
            }
            catch (Exception e) when (e is OpenXmlPackageException or InvalidOperationException or IOException or InvalidDataException)
            {
                errors.Add($"/{entry.FullName}: the workbook does not open: {e.Message}");
            }
        }
        return errors;
    }
    catch (Exception e) when (e is OpenXmlPackageException or InvalidOperationException or IOException or InvalidDataException)
    {
        return new List<string> { $"the package does not open: {e.Message}" };
    }
}

static HashSet<string> ExpectedFailures(string listPath)
{
    var names = new HashSet<string>(StringComparer.Ordinal);
    if (!File.Exists(listPath))
    {
        return names;
    }
    using var list = JsonDocument.Parse(File.ReadAllText(listPath));
    foreach (var entry in list.RootElement.EnumerateObject())
    {
        if (entry.Name.StartsWith('$'))
        {
            continue;
        }
        var checks = entry.Value.GetProperty("checks").EnumerateArray().Select(c => c.GetString());
        if (checks.Contains("schema"))
        {
            names.Add(entry.Name);
        }
    }
    return names;
}
