using Veka.Interop;

namespace Veka;

/// <summary>Where the colors of Abstract Waves come from.</summary>
public enum WavesPalette
{
    /// <summary>The color of the app.</summary>
    Accent,
    Original,
    Amethyst,
    Ocean,
    Aurora,
    Sunset,
    Silver,
    /// <summary>The gradient of Veka's logo.</summary>
    Veka,
}

/// <summary>When Abstract Waves shows its colors.</summary>
public enum WavesChroma
{
    Always,
    /// <summary>With the keyboard focus or after the last press.</summary>
    Focus,
    Monochrome,
}

/// <summary>The matter of a surface: a blurred material, a panel, or Abstract Waves.</summary>
public sealed unsafe class Material : INativeValue
{
    private delegate void Change(VekaMaterial* material, ref Scratch scratch);

    private readonly VekaMaterialStyle style;
    private readonly Change[] changes;

    private Material(VekaMaterialStyle style, params Change[] changes)
    {
        this.style = style;
        this.changes = changes;
    }

    /// <summary>The translucent matter that bends what is behind it, and undulates.</summary>
    public static Material AbstractWaves { get; } = new(VekaMaterialStyle.AbstractWaves);

    /// <summary>The still and neutral matter of sidebars, cards and bars.</summary>
    public static Material Panel { get; } = new(VekaMaterialStyle.Panel);

    public static Material UltraThin { get; } = new(VekaMaterialStyle.UltraThin);

    public static Material Thin { get; } = new(VekaMaterialStyle.Thin);

    /// <summary>The one to start with.</summary>
    public static Material Regular { get; } = new(VekaMaterialStyle.Regular);

    public static Material Thick { get; } = new(VekaMaterialStyle.Thick);

    public static Material UltraThick { get; } = new(VekaMaterialStyle.UltraThick);

    private Material With(Change change) => new(style, [.. changes, change]);

    private Material Set(VekaMaterialSetting setting, double value) =>
        With((VekaMaterial* m, ref Scratch _) => App.Check(Native.veka_material_set(m, setting, (float)value)));

    /// <summary>The height of the waves.</summary>
    public Material Amplitude(double value) => Set(VekaMaterialSetting.Amplitude, value);

    /// <summary>The size of the waves, in points.</summary>
    public Material WaveSize(double value) => Set(VekaMaterialSetting.WaveSize, value);

    /// <summary>1: normal, 0: still.</summary>
    public Material Speed(double value) => Set(VekaMaterialSetting.Speed, value);

    /// <summary>The relief of the surface (1: a panel; less for a small control).</summary>
    public Material Intensity(double value) => Set(VekaMaterialSetting.Intensity, value);

    /// <summary>How far the relief moves what is behind.</summary>
    public Material Refraction(double value) => Set(VekaMaterialSetting.Refraction, value);

    /// <summary>The blur of what is seen through, in points.</summary>
    public Material Blur(double value) => Set(VekaMaterialSetting.Blur, value);

    /// <summary>From 0 to 1.</summary>
    public Material Opacity(double value) => Set(VekaMaterialSetting.Opacity, value);

    /// <summary>0: the full matter, 1: only what is seen through.</summary>
    public Material Clarity(double value) => Set(VekaMaterialSetting.Clarity, value);

    public Material Palette(WavesPalette palette) =>
        With((VekaMaterial* m, ref Scratch _) =>
            App.Check(Native.veka_material_set_palette(m, (VekaWavesPalette)palette)));

    /// <summary>A gradient of your own instead of a palette.</summary>
    public Material Spectrum(Paint spectrum) =>
        With((VekaMaterial* m, ref Scratch scratch) =>
            App.Check(Native.veka_material_set_spectrum(m, spectrum.Make(ref scratch))));

    public Material Chroma(WavesChroma chroma) =>
        With((VekaMaterial* m, ref Scratch _) => App.Check(Native.veka_material_set_chroma(m, (VekaWavesChroma)chroma)));

    /// <summary>Gives way under the pointer.</summary>
    public Material Interactive(bool interactive = true) =>
        With((VekaMaterial* m, ref Scratch _) => App.Check(Native.veka_material_set_interactive(m, interactive)));

    public Material Shape(ClipShape shape, double cornerRadius = 0) =>
        With((VekaMaterial* m, ref Scratch _) =>
            App.Check(Native.veka_material_set_shape(m, Enum.Parse<VekaBackdropShape>(shape.ToString()), (float)cornerRadius)));

    void INativeValue.Write(VekaValue* to, ref Scratch scratch)
    {
        var material = scratch.Free(Native.veka_material_new(style));
        foreach (var change in changes)
        {
            change(material, ref scratch);
        }
        *to = Native.veka_material_value(material);
    }
}
