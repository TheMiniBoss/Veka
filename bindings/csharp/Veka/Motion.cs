using Veka.Interop;

namespace Veka;

/// <summary>How a change moves: a curve and its duration in seconds, or a spring.</summary>
public sealed unsafe class Animation : INativeValue
{
    private Animation(VekaAnimation native) => Native = native;

    internal VekaAnimation Native { get; }

    internal Value Value => Veka.Value.Native(this);

    void INativeValue.Write(VekaValue* to, ref Scratch scratch) => *to = Interop.Native.veka_animation_value(Native);

    public static Animation Linear(double duration) => new(Interop.Native.veka_animation_linear((float)duration));

    public static Animation EaseIn(double duration) => new(Interop.Native.veka_animation_ease_in((float)duration));

    public static Animation EaseOut(double duration) => new(Interop.Native.veka_animation_ease_out((float)duration));

    public static Animation EaseInOut(double duration) => new(Interop.Native.veka_animation_ease_in_out((float)duration));

    /// <summary>A spring: how long it takes, and how little it bounces (1: not at all).</summary>
    public static Animation Spring(double response = 0.5, double dampingFraction = 0.825) =>
        new(Interop.Native.veka_animation_spring((float)response, (float)dampingFraction));

    /// <summary>A spring without a bounce.</summary>
    public static Animation Smooth => new(Interop.Native.veka_animation_smooth());

    /// <summary>A quick spring, with a small bounce.</summary>
    public static Animation Snappy => new(Interop.Native.veka_animation_snappy());

    /// <summary>A spring that bounces.</summary>
    public static Animation Bouncy => new(Interop.Native.veka_animation_bouncy());

    public Animation Delay(double seconds) => new(Interop.Native.veka_animation_delay(Native, (float)seconds));

    public Animation Speed(double speed) => new(Interop.Native.veka_animation_speed(Native, (float)speed));

    public Animation Repeat(int count, bool autoreverses = true) =>
        new(Interop.Native.veka_animation_repeat(Native, (uint)count, autoreverses));

    public Animation RepeatForever(bool autoreverses = true) =>
        new(Interop.Native.veka_animation_repeat_forever(Native, autoreverses));
}

/// <summary>A side of a view.</summary>
public enum Edge
{
    Leading,
    Trailing,
    Top,
    Bottom,
}

/// <summary>How a view comes in and goes out.</summary>
public sealed unsafe class Transition : INativeValue
{
    private delegate VekaTransition* Function();

    private readonly Function create;

    private Transition(Function create) => this.create = create;

    void INativeValue.Write(VekaValue* to, ref Scratch scratch) =>
        *to = Native.veka_transition_value(scratch.Free(create()));

    public static Transition Identity { get; } = new(() => Native.veka_transition_identity());

    public static Transition Opacity { get; } = new(() => Native.veka_transition_opacity());

    public static Transition Slide { get; } = new(() => Native.veka_transition_slide());

    /// <summary>Grows from <paramref name="from"/> times its size.</summary>
    public static Transition Scale(double from = 0) => new(() => Native.veka_transition_scale((float)from));

    public static Transition Move(Edge edge) => new(() => Native.veka_transition_move((VekaEdge)edge));

    /// <summary>Comes from <paramref name="from"/>, and pushes what it replaces.</summary>
    public static Transition Push(Edge from) => new(() => Native.veka_transition_push((VekaEdge)from));

    public static Transition Offset(double x, double y) => new(() => Native.veka_transition_offset((float)x, (float)y));

    public static Transition Blur(double radius) => new(() => Native.veka_transition_blur((float)radius));

    /// <summary>Both at once.</summary>
    public Transition Combined(Transition other) =>
        new(() => Native.veka_transition_combined(create(), other.create()));

    /// <summary>One to come in, another to go out.</summary>
    public static Transition Asymmetric(Transition insertion, Transition removal) =>
        new(() => Native.veka_transition_asymmetric(insertion.create(), removal.create()));
}
