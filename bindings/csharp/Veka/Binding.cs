using System.Runtime.InteropServices;
using Veka.Interop;

namespace Veka;

/// <summary>A value that a control reads and changes. Made from a state: <c>name.Binding</c>.</summary>
public abstract class Binding : INativeValue
{
    private protected Binding()
    {
    }

    private protected abstract Value Read();

    private protected abstract void Change(Value value);

    unsafe void INativeValue.Write(VekaValue* to, ref Scratch scratch) =>
        *to = Native.veka_binding_owned(&Get, &Set, Callbacks.Own(this), &Callbacks.Free);

    /// <summary>What the last value read points to.</summary>
    [ThreadStatic]
    private static Scratch lent;

    [UnmanagedCallersOnly]
    private static unsafe void Get(void* user, VekaValue* value)
    {
        try
        {
            lent.Dispose();
            Callbacks.Target<Binding>(user).Read().Write(value, ref lent);
        }
        catch (Exception e) when (App.Handle(e))
        {
        }
    }

    [UnmanagedCallersOnly]
    private static unsafe void Set(void* user, VekaValue* value)
    {
        try
        {
            Callbacks.Target<Binding>(user).Change(Value.Read(value));
        }
        catch (Exception e) when (App.Handle(e))
        {
        }
    }
}

/// <summary>A <typeparamref name="T"/> that a control reads with <paramref name="get"/> and changes with
/// <paramref name="set"/>.</summary>
public sealed class Binding<T>(Func<T> get, Action<T> set) : Binding
{
    public T Value
    {
        get => get();
        set => set(value);
    }

    /// <summary>A part of the value, or the same value seen otherwise.</summary>
    public Binding<U> Select<U>(Func<T, U> get, Func<T, U, T> set) =>
        new(() => get(Value), v => Value = set(Value, v));

    private protected override Value Read() => Veka.Value.Of(Value);

    private protected override void Change(Value value) => Value = value.To<T>();
}
