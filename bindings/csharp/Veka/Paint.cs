using Veka.Interop;

namespace Veka;

/// <summary>A point of a shape, from (0, 0) at the top left to (1, 1) at the bottom right.</summary>
public readonly record struct UnitPoint(double X, double Y)
{
    public static UnitPoint TopLeading => new(0, 0);

    public static UnitPoint Top => new(0.5, 0);

    public static UnitPoint TopTrailing => new(1, 0);

    public static UnitPoint Leading => new(0, 0.5);

    public static UnitPoint Center => new(0.5, 0.5);

    public static UnitPoint Trailing => new(1, 0.5);

    public static UnitPoint BottomLeading => new(0, 1);

    public static UnitPoint Bottom => new(0.5, 1);

    public static UnitPoint BottomTrailing => new(1, 1);

    internal VekaUnitPoint Native => new() { x = (float)X, y = (float)Y };
}

/// <summary>
/// What fills a shape or a text: a color, a color of the theme (<c>Paint.Accent</c>, light and dark), or a
/// gradient. A <see cref="Color"/> is one.
/// </summary>
public abstract unsafe class Paint : INativeValue
{
    private protected Paint()
    {
    }

    private protected abstract VekaPaint* Create(ref Scratch scratch);

    /// <summary>A color goes as it is.</summary>
    internal virtual Value Value => Veka.Value.Native(this);

    internal VekaPaint* Make(ref Scratch scratch)
    {
        var paint = Create(ref scratch);
        return paint is null ? throw VekaException.Last() : paint;
    }

    void INativeValue.Write(VekaValue* to, ref Scratch scratch) =>
        *to = Native.veka_paint_value(scratch.Free(Make(ref scratch)));

    public static implicit operator Paint(Color color) => new Solid(color);

    // The colors of the theme.

    /// <summary>The color of the app.</summary>
    public static ThemePaint Accent => new("Accent");

    /// <summary>The accent color chosen in the settings of the system.</summary>
    public static ThemePaint SystemAccent => new("SystemAccent");

    public static ThemePaint Tint => new("Tint");

    /// <summary>Texts and icons.</summary>
    public static ThemePaint Foreground => new("Foreground");

    public static ThemePaint Background => new("Background");

    public static ThemePaint WindowBackground => new("WindowBackground");

    public static ThemePaint Separator => new("Separator");

    public static ThemePaint Selection => new("Selection");

    public static ThemePaint Placeholder => new("Placeholder");

    public static ThemePaint Link => new("Link");

    /// <summary>The neutral background of a control.</summary>
    public static ThemePaint Fill => new("Fill");

    public static ThemePaint Success => new("Success");

    public static ThemePaint Warning => new("Warning");

    public static ThemePaint Danger => new("Danger");

    public static ThemePaint Black => new("Black");

    public static ThemePaint White => new("White");

    public static ThemePaint Gray => new("Gray");

    public static ThemePaint Red => new("Red");

    public static ThemePaint Orange => new("Orange");

    public static ThemePaint Yellow => new("Yellow");

    public static ThemePaint Green => new("Green");

    public static ThemePaint Mint => new("Mint");

    public static ThemePaint Teal => new("Teal");

    public static ThemePaint Cyan => new("Cyan");

    public static ThemePaint Blue => new("Blue");

    public static ThemePaint Indigo => new("Indigo");

    public static ThemePaint Purple => new("Purple");

    public static ThemePaint Pink => new("Pink");

    public static ThemePaint Brown => new("Brown");

    public static ThemePaint Clear => new("Clear");

    /// <summary>A color of the theme by its name: one of your own, or the one of a control (<c>"ButtonBackground"</c>).</summary>
    public static ThemePaint Token(string name) => new(name);

    // The gradients, their colors spread evenly.

    public static Paint LinearGradient(UnitPoint from, UnitPoint to, params Color[] colors) =>
        new Gradient(colors, (c, n) => Native.veka_linear_gradient(c, n, from.Native, to.Native));

    /// <summary>From <paramref name="center"/>, radii in points.</summary>
    public static Paint RadialGradient(UnitPoint center, double startRadius, double endRadius, params Color[] colors) =>
        new Gradient(colors, (c, n) =>
            Native.veka_radial_gradient(c, n, center.Native, (float)startRadius, (float)endRadius));

    /// <summary>Around <paramref name="center"/>, angles in degrees.</summary>
    public static Paint AngularGradient(UnitPoint center, double startAngle, double endAngle, params Color[] colors) =>
        new Gradient(colors, (c, n) =>
            Native.veka_angular_gradient(c, n, center.Native, (float)startAngle, (float)endAngle));

    private sealed class Solid(Color color) : Paint
    {
        internal override Value Value => color;

        private protected override VekaPaint* Create(ref Scratch scratch) => Native.veka_solid(color.Native);
    }

    private delegate VekaPaint* GradientFunction(VekaColor* colors, nuint count);

    private sealed class Gradient(Color[] colors, GradientFunction make) : Paint
    {
        private protected override VekaPaint* Create(ref Scratch scratch)
        {
            var c = scratch.Array<VekaColor>(colors.Length);
            for (var i = 0; i < colors.Length; i++)
            {
                c[i] = colors[i].Native;
            }
            return make(c, (nuint)colors.Length);
        }
    }
}

/// <summary>A color of the theme, and its paler levels.</summary>
public sealed unsafe class ThemePaint : Paint
{
    private readonly string name;
    private readonly VekaHierarchy level;

    internal ThemePaint(string name, VekaHierarchy level = VekaHierarchy.Primary)
    {
        this.name = name;
        this.level = level;
    }

    public Paint Secondary => new ThemePaint(name, VekaHierarchy.Secondary);

    public Paint Tertiary => new ThemePaint(name, VekaHierarchy.Tertiary);

    public Paint Quaternary => new ThemePaint(name, VekaHierarchy.Quaternary);

    private protected override VekaPaint* Create(ref Scratch scratch) => Native.veka_token(scratch.Text(name), level);
}

/// <summary>
/// A theme: the colors and the measures it changes, over those of <paramref name="parent"/> or of Veka.
/// <code>new Theme("Ocean") { Colors = { ["Accent"] = (Color.Hex(0x0E7C86), Color.Hex(0x4FD1C5)) } }</code>
/// </summary>
public sealed unsafe class Theme(string name, Theme? parent = null) : INativeValue
{
    /// <summary>A color by the name of its token, in light and in dark.</summary>
    public Dictionary<string, (Paint Light, Paint Dark)> Colors { get; } = [];

    /// <summary>A measure by its name: <c>"spacing.small"</c>, <c>"radius.medium"</c>.</summary>
    public Dictionary<string, double> Metrics { get; } = [];

    private VekaTheme* Create(ref Scratch scratch)
    {
        var theme = Native.veka_theme_new(scratch.Text(name), parent is null ? null : parent.Create(ref scratch));
        if (theme is null)
        {
            throw VekaException.Last();
        }
        scratch.Free(theme);
        foreach (var (token, (light, dark)) in Colors)
        {
            App.Check(Native.veka_theme_set_color(theme, scratch.Text(token), light.Make(ref scratch), dark.Make(ref scratch)));
        }
        foreach (var (metric, value) in Metrics)
        {
            App.Check(Native.veka_theme_set_metric(theme, scratch.Text(metric), (float)value));
        }
        return theme;
    }

    void INativeValue.Write(VekaValue* to, ref Scratch scratch) => *to = Native.veka_theme_value(Create(ref scratch));
}
