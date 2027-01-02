namespace Veka;

/// <summary>A color in sRGB, components from 0 to 1. It does not follow the theme: see <see cref="Paint"/>.</summary>
public readonly record struct Color(float R, float G, float B, float A = 1)
{
    internal Color(Interop.VekaColor c) : this(c.r, c.g, c.b, c.a)
    {
    }

    internal Interop.VekaColor Native => new() { r = R, g = G, b = B, a = A };

    /// <summary>From <c>0xRRGGBB</c>.</summary>
    public static Color Hex(uint rgb) =>
        new(((rgb >> 16) & 0xFF) / 255f, ((rgb >> 8) & 0xFF) / 255f, (rgb & 0xFF) / 255f);

    /// <summary>The same color, its opacity multiplied by <paramref name="amount"/>.</summary>
    public Color Opacity(double amount) => this with { A = A * (float)amount };
}

/// <summary>A space between views: points, or a step of Veka's scale, which a theme may change.</summary>
public readonly struct Spacing
{
    internal Value Value { get; }

    private Spacing(Value value) => Value = value;

    private static unsafe Spacing Named(ReadOnlySpan<byte> name) => new(Value.Name(Utf8.Literal(name)));

    /// <summary>2 points.</summary>
    public static Spacing Xxs => Named("xxs"u8);

    /// <summary>4 points.</summary>
    public static Spacing Xs => Named("xs"u8);

    /// <summary>8 points.</summary>
    public static Spacing Small => Named("small"u8);

    /// <summary>12 points.</summary>
    public static Spacing Medium => Named("medium"u8);

    /// <summary>16 points.</summary>
    public static Spacing Large => Named("large"u8);

    /// <summary>24 points.</summary>
    public static Spacing Xl => Named("xl"u8);

    /// <summary>32 points.</summary>
    public static Spacing Xxl => Named("xxl"u8);

    public static implicit operator Spacing(double points) => new(points);
}

/// <summary>The radius of a corner: points, a step of Veka's scale, a capsule, or the corner around.</summary>
public readonly struct CornerRadius
{
    internal Value Value { get; }

    private CornerRadius(Value value) => Value = value;

    private static unsafe CornerRadius Named(ReadOnlySpan<byte> name) => new(Value.Name(Utf8.Literal(name)));

    /// <summary>4 points.</summary>
    public static CornerRadius Small => Named("small"u8);

    /// <summary>8 points.</summary>
    public static CornerRadius Medium => Named("medium"u8);

    /// <summary>16 points.</summary>
    public static CornerRadius Large => Named("large"u8);

    /// <summary>Half the height.</summary>
    public static CornerRadius Capsule => Named("capsule"u8);

    /// <summary>The corner of the view around, less the space between them.</summary>
    public static CornerRadius Concentric => Named("concentric"u8);

    public static implicit operator CornerRadius(double points) => new(points);
}

/// <summary>A weight: a name, or any number from 1 to 1000.</summary>
public readonly struct FontWeight
{
    internal Value Value { get; }

    private FontWeight(Value value) => Value = value;

    private static unsafe FontWeight Named(ReadOnlySpan<byte> name) => new(Value.Name(Utf8.Literal(name)));

    public static FontWeight Thin => Named("thin"u8);

    public static FontWeight UltraLight => Named("ultraLight"u8);

    public static FontWeight Light => Named("light"u8);

    public static FontWeight Regular => Named("regular"u8);

    public static FontWeight Medium => Named("medium"u8);

    public static FontWeight Semibold => Named("semibold"u8);

    public static FontWeight Bold => Named("bold"u8);

    public static FontWeight Heavy => Named("heavy"u8);

    public static FontWeight Black => Named("black"u8);

    public static implicit operator FontWeight(double weight) => new(weight);
}

/// <summary>The lowest and the highest value: <c>(0, 100)</c>.</summary>
public readonly record struct ValueRange(double Min, double Max)
{
    internal Value Value => new Value[] { Min, Max };

    public static implicit operator ValueRange((double Min, double Max) range) => new(range.Min, range.Max);
}

/// <summary>Horizontal, vertical, or both.</summary>
[Flags]
public enum Axes
{
    Horizontal = 1,
    Vertical = 2,
    Both = Horizontal | Vertical,
}

/// <summary>The keys held with another one.</summary>
[Flags]
public enum KeyModifiers
{
    None = 0,
    /// <summary>⌘ on the Mac, Ctrl elsewhere.</summary>
    Command = 1,
    Shift = 2,
    /// <summary>⌥ on the Mac, Alt elsewhere.</summary>
    Option = 4,
    /// <summary>Ctrl, on every system.</summary>
    Control = 8,
}

/// <summary>A key: a character (<c>"s"</c>), or one of these.</summary>
public readonly struct Key
{
    internal Value Value { get; }

    private Key(string name) => Value = name;

    public static Key Return => new("return");

    public static Key Tab => new("tab");

    public static Key Escape => new("escape");

    /// <summary>The key that deletes the character before the cursor.</summary>
    public static Key Delete => new("delete");

    public static Key DeleteForward => new("deleteForward");

    public static Key Insert => new("insert");

    public static Key LeftArrow => new("leftArrow");

    public static Key RightArrow => new("rightArrow");

    public static Key UpArrow => new("upArrow");

    public static Key DownArrow => new("downArrow");

    public static Key Home => new("home");

    public static Key End => new("end");

    public static Key PageUp => new("pageUp");

    public static Key PageDown => new("pageDown");

    public static Key Space => new("space");

    /// <summary>F1 to F24.</summary>
    public static Key F(int number) => new($"f{number}");

    /// <summary>For <c>KeyboardShortcut</c>: Return, the button that answers by default.</summary>
    public static Key DefaultAction => new("defaultAction");

    /// <summary>For <c>KeyboardShortcut</c>: Escape, the button that cancels.</summary>
    public static Key CancelAction => new("cancelAction");

    public static implicit operator Key(string character) => new(character);

    public static implicit operator Key(char character) => new(character.ToString());
}

internal static class Flags
{
    internal static Value Value(this Axes axes) => Names(axes.HasFlag(Axes.Horizontal) ? "horizontal" : null,
        axes.HasFlag(Axes.Vertical) ? "vertical" : null);

    internal static Value Value(this KeyModifiers m) => Names(
        m.HasFlag(KeyModifiers.Command) ? "command" : null,
        m.HasFlag(KeyModifiers.Shift) ? "shift" : null,
        m.HasFlag(KeyModifiers.Option) ? "option" : null,
        m.HasFlag(KeyModifiers.Control) ? "control" : null);

    private static Value Names(params string?[] names) =>
        names.Where(n => n is not null).Select(n => (Value)n).ToArray();
}
