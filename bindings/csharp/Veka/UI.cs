using Veka.Interop;

namespace Veka;

/// <summary>
/// The views of Veka. Write <c>using static Veka.UI;</c> at the top of a file, then
/// <c>VStack(spacing: 16, Text("Hello"), Button("Add", Add))</c>.
/// </summary>
public static unsafe partial class UI
{
    /// <summary>A text, translated when a catalog has it.</summary>
    public static Element Text(string content) =>
        new Node(Utf8.Literal("Text"u8), null).With(Utf8.Literal("content"u8), content);

    /// <summary>A text shown as it is, never translated: what the user wrote, a name.</summary>
    public static Element Verbatim(string content) =>
        new Node(Utf8.Literal("Text"u8), null).With(Utf8.Literal("verbatim"u8), content);

    /// <summary>A text in Markdown: <c>**bold**</c>, <c>*italic*</c>, <c>`code`</c>, <c>[link](url)</c>.</summary>
    public static Element Markdown(string text) =>
        new Made((ref Scratch s) => Native.veka_text_markdown(s.Text(text)));

    /// <summary>A PNG or JPEG picture.</summary>
    public static Element Image(byte[] data) => new Made((ref Scratch _) =>
    {
        fixed (byte* p = data)
        {
            return Native.veka_image_decode(p, (nuint)data.Length);
        }
    });

    /// <summary>
    /// An element per item, in the view around: <c>VStack(ForEach(names, n =&gt; Text(n)))</c>. With
    /// <paramref name="id"/>, an item keeps its states and moves with an animation when the order changes.
    /// </summary>
    public static Element ForEach<T>(IEnumerable<T> items, Func<T, Element> content, Func<T, Value>? id = null) =>
        new Group([.. items.Select(i => id is null ? content(i) : content(i).Id(id(i)))]);

    /// <summary>Several elements as one, which take their places in the view around.</summary>
    public static Element Group(params Element?[] children) => new Group(children);
}
