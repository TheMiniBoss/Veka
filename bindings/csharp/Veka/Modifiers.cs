using Veka.Interop;

namespace Veka;

/// <summary>What changes a view: <c>Text("Hello").Font(Font.Title).Padding(24)</c>.</summary>
public static unsafe partial class Modifiers
{
    /// <summary>
    /// The identity of a view among its siblings: it keeps its states when they move. With another identity, it
    /// is another view.
    /// </summary>
    public static Element Id(this Element element, Value id) => new Changed(element, (VekaElement* e, ref Scratch s) =>
    {
        VekaValue value;
        id.Write(&value, ref s);
        return value.kind == VekaValueKind.Int
            ? Native.veka_id(e, value.data.integer)
            : Native.veka_id_named(e, s.Text(id.ToString()));
    });

    /// <summary>The value of a choice of a <c>Picker</c> or of a tab.</summary>
    public static Element Tag(this Element element, Value tag) => element.Id(tag);

    /// <summary>A text shown when the pointer stays on the view.</summary>
    public static Element Help(this Element element, string text) =>
        new Changed(element, (VekaElement* e, ref Scratch s) => Native.veka_help(e, s.Text(text)));

    /// <summary>Animates what changes in the view when <paramref name="value"/> changes.</summary>
    public static Element Animation(this Element element, Animation animation, Value value) =>
        new Node(Utf8.Literal("animation"u8), element)
            .With(Utf8.Literal("spec"u8), animation)
            .With(Utf8.Literal("value"u8), value);

    /// <summary>A style of your own, as a function: <c>view.Apply(Card)</c>.</summary>
    public static Element Apply(this Element element, Func<Element, Element> modifier) => modifier(element);
}
