using System.Collections;
using System.Globalization;
using Veka.Interop;

namespace Veka;

/// <summary>
/// A simple value given to a view: a number, a text, a boolean, a color, a date, an enum, or several of them.
/// C# makes it from any of these.
/// </summary>
public readonly struct Value : IEquatable<Value>
{
    private enum Kind : byte { None, Bool, Int, Number, Text, Name, Color, Array, Native }

    private readonly Kind kind;
    private readonly long bits;
    private readonly object? content;

    private Value(Kind kind, long bits, object? content = null)
    {
        this.kind = kind;
        this.bits = bits;
        this.content = content;
    }

    /// <summary>No value: the parameter is left out.</summary>
    internal bool IsNone => kind == Kind.None;

    public static implicit operator Value(bool value) => new(Kind.Bool, value ? 1 : 0);

    public static implicit operator Value(int value) => new(Kind.Int, value);

    public static implicit operator Value(long value) => new(Kind.Int, value);

    public static implicit operator Value(double value) => new(Kind.Number, BitConverter.DoubleToInt64Bits(value));

    public static implicit operator Value(string? value) => value is null ? default : new(Kind.Text, 0, value);

    public static implicit operator Value(Color value) => new(Kind.Color, 0, value);

    public static implicit operator Value(DateOnly value) => value.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture);

    public static implicit operator Value(TimeOnly value) => value.ToString("HH:mm", CultureInfo.InvariantCulture);

    public static implicit operator Value(DateTime value) => value.ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture);

    public static implicit operator Value(Enum value) => value.ToString();

    public static implicit operator Value(Value[] values) => new(Kind.Array, 0, values);

    /// <summary>The name of an enum of Veka: a literal.</summary>
    internal static unsafe Value Name(byte* literal) => new(Kind.Name, (long)literal);

    /// <summary>A paint, an action, a binding…</summary>
    internal static Value Native(INativeValue? value) => value is null ? default : new(Kind.Native, 0, value);

    /// <summary>The value of a state: also the kinds C# does not convert by itself.</summary>
    internal static Value Of(object? value) => value switch
    {
        null => default,
        Value v => v,
        bool v => v,
        int v => v,
        long v => v,
        double v => v,
        float v => v,
        string v => v,
        Color v => v,
        DateOnly v => v,
        TimeOnly v => v,
        DateTime v => v,
        Enum v => v,
        byte or sbyte or short or ushort or uint => Convert.ToInt64(value, CultureInfo.InvariantCulture),
        decimal v => (double)v,
        Guid v => v.ToString(),
        IEnumerable v => v.Cast<object?>().Select(Of).ToArray(),
        _ => throw new ArgumentException($"a view cannot take a {value.GetType().Name}: give it a number, a text, a boolean, a color, a date or an enum"),
    };

    /// <summary>The value as a <typeparamref name="T"/>, the type of a state.</summary>
    internal T To<T>()
    {
        var type = Nullable.GetUnderlyingType(typeof(T)) ?? typeof(T);
        // What the views write when nothing is chosen.
        if (default(T) is null && (IsNone || (type != typeof(string) && (this == "" || (kind == Kind.Int && bits == -1)))))
        {
            return default!;
        }
        return (T)To(type);
    }

    private object To(Type type)
    {
        if (type == typeof(Value))
        {
            return this;
        }
        if (type.IsEnum)
        {
            return kind == Kind.Int ? Enum.ToObject(type, bits) : Enum.Parse(type, Text);
        }
        if (type == typeof(bool)) return kind == Kind.Bool && bits != 0;
        if (type == typeof(string)) return Text;
        if (type == typeof(Color)) return content is Color c ? c : throw Wrong(type);
        if (type == typeof(double)) return Number;
        if (type == typeof(float)) return (float)Number;
        if (type == typeof(decimal)) return (decimal)Number;
        if (type == typeof(int)) return checked((int)Integer);
        if (type == typeof(long)) return Integer;
        if (type == typeof(DateOnly)) return DateOnly.Parse(Text, CultureInfo.InvariantCulture);
        if (type == typeof(TimeOnly)) return TimeOnly.Parse(Text, CultureInfo.InvariantCulture);
        if (type == typeof(DateTime)) return DateTime.Parse(Text, CultureInfo.InvariantCulture);
        if (type == typeof(Guid)) return Guid.Parse(Text);
        if (type == typeof(Value[])) return Items;
        if (type == typeof(int[])) return Items.Select(v => checked((int)v.Integer)).ToArray();
        if (type == typeof(string[])) return Items.Select(v => v.Text).ToArray();
        if (type == typeof(Guid[])) return Items.Select(v => Guid.Parse(v.Text)).ToArray();
        if (type.IsInstanceOfType(Text)) return Text;
        throw Wrong(type);
    }

    private ArgumentException Wrong(Type type) => new($"a view gave {this}, which is not a {type.Name}");

    private Value[] Items => content as Value[] ?? [];

    private double Number => kind switch
    {
        Kind.Int => bits,
        Kind.Number => BitConverter.Int64BitsToDouble(bits),
        _ => 0,
    };

    private long Integer => kind == Kind.Number ? (long)Math.Round(Number) : kind == Kind.Int ? bits : 0;

    private string Text => content as string ?? "";

    public override string ToString() => kind switch
    {
        Kind.None => "",
        Kind.Bool => bits != 0 ? "true" : "false",
        Kind.Int => bits.ToString(CultureInfo.InvariantCulture),
        Kind.Number => Number.ToString(CultureInfo.InvariantCulture),
        Kind.Name => NameText,
        Kind.Array => $"[{string.Join(", ", Items)}]",
        _ => content?.ToString() ?? "",
    };

    private unsafe string NameText => Utf8.Read((byte*)bits)!;

    public bool Equals(Value other) =>
        kind == other.kind && bits == other.bits
        && (kind == Kind.Array ? Items.AsSpan().SequenceEqual(other.Items) : Equals(content, other.content));

    public override bool Equals(object? other) => other is Value v && Equals(v);

    public override int GetHashCode() => HashCode.Combine(kind, bits, kind == Kind.Array ? Items.Length : content);

    public static bool operator ==(Value a, Value b) => a.Equals(b);

    public static bool operator !=(Value a, Value b) => !a.Equals(b);

    /// <summary>Writes the value for Veka; <paramref name="scratch"/> keeps what it points to.</summary>
    internal unsafe void Write(VekaValue* to, ref Scratch scratch)
    {
        switch (kind)
        {
            case Kind.Bool:
                to->kind = VekaValueKind.Bool;
                to->data.boolean = bits != 0;
                break;
            case Kind.Int:
                to->kind = VekaValueKind.Int;
                to->data.integer = bits;
                break;
            case Kind.Number:
                to->kind = VekaValueKind.Number;
                to->data.number = Number;
                break;
            case Kind.Text:
                to->kind = VekaValueKind.String;
                to->data.@string = scratch.Text(Text);
                break;
            case Kind.Name:
                to->kind = VekaValueKind.Enum;
                to->data.@string = (byte*)bits;
                break;
            case Kind.Color:
                to->kind = VekaValueKind.Color;
                to->data.color = ((Color)content!).Native;
                break;
            case Kind.Array:
                var items = Items;
                var array = scratch.Array<VekaValue>(items.Length);
                for (var i = 0; i < items.Length; i++)
                {
                    items[i].Write(&array[i], ref scratch);
                }
                *to = Interop.Native.veka_array(array, (nuint)items.Length);
                break;
            case Kind.Native:
                ((INativeValue)content!).Write(to, ref scratch);
                break;
            default:
                // An empty text: "nothing" for a selection.
                to->kind = VekaValueKind.String;
                to->data.@string = Utf8.Literal(""u8);
                break;
        }
    }

    /// <summary>A value given by Veka, copied.</summary>
    internal static unsafe Value Read(VekaValue* from) => from->kind switch
    {
        VekaValueKind.Bool => from->data.boolean,
        VekaValueKind.Int => from->data.integer,
        VekaValueKind.Number => from->data.number,
        VekaValueKind.String or VekaValueKind.Enum => Utf8.Read(from->data.@string),
        VekaValueKind.Color => new Color(from->data.color),
        VekaValueKind.Array => ReadArray(from->data.array),
        _ => default,
    };

    private static unsafe Value ReadArray(VekaValueArray array)
    {
        var items = new Value[(int)array.count];
        for (var i = 0; i < items.Length; i++)
        {
            items[i] = Read(&array.items[i]);
        }
        return items;
    }
}

/// <summary>A value that Veka takes as an object: a paint, a theme, an action, a binding…</summary>
internal unsafe interface INativeValue
{
    void Write(VekaValue* to, ref Scratch scratch);
}

internal sealed unsafe class ActionValue(Action action) : INativeValue
{
    public void Write(VekaValue* to, ref Scratch scratch) =>
        *to = Native.veka_action_owned(&Callbacks.Invoke, Callbacks.Own(action), &Callbacks.Free);
}
