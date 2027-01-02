using System.Runtime.InteropServices;
using Veka.Interop;

namespace Veka;

/// <summary>
/// A piece of interface: a text, a stack, a view of your own… It only describes what to show: Veka builds it
/// when it needs to.
/// </summary>
public abstract unsafe class Element
{
    private protected Element()
    {
    }

    /// <summary>The element for Veka, which owns it. Never NULL: an error is a <see cref="VekaException"/>.</summary>
    internal abstract VekaElement* Build();

    private protected static VekaElement* Check(VekaElement* element) =>
        element is null ? throw VekaException.Last() : element;

    /// <summary>The children to build: a group gives its own, and null is nothing.</summary>
    private protected static void Flatten(Element?[] children, List<Element> to)
    {
        foreach (var child in children)
        {
            switch (child)
            {
                case null: break;
                case Group g: Flatten(g.Children, to); break;
                default: to.Add(child); break;
            }
        }
    }
}

/// <summary>Several elements, which take their places in the view around them.</summary>
internal sealed unsafe class Group(Element?[] children) : Element
{
    internal Element?[] Children => children;

    /// <summary>Alone, where a single element is expected.</summary>
    internal override VekaElement* Build() => new Node(Utf8.Literal("VStack"u8), null, children).Build();
}

/// <summary>A view or a modifier of the schema, with its parameters.</summary>
internal sealed unsafe class Node(byte* name, Element? element, Element?[]? children = null) : Element
{
    private readonly List<(nint Name, Value Value)> values = [];

    internal Node With(byte* parameter, Value? value)
    {
        if (value is { IsNone: false } v)
        {
            values.Add(((nint)parameter, v));
        }
        return this;
    }

    internal Node With(byte* parameter, string? text) => With(parameter, (Value)text);

    internal Node With(byte* parameter, double? number) => With(parameter, number is { } n ? (Value?)n : null);

    internal Node With(byte* parameter, Action? action) =>
        With(parameter, Value.Native(action is null ? null : new ActionValue(action)));

    internal Node With(byte* parameter, Binding? binding) => With(parameter, Value.Native(binding));

    internal Node With(byte* parameter, Paint? paint) => With(parameter, paint?.Value);

    internal Node With(byte* parameter, Theme? theme) => With(parameter, Value.Native(theme));

    internal Node With(byte* parameter, Transition? transition) => With(parameter, Value.Native(transition));

    internal Node With(byte* parameter, Material? material) => With(parameter, Value.Native(material));

    internal Node With(byte* parameter, Animation? animation) => With(parameter, animation?.Value);

    internal Node With(byte* parameter, Spacing? spacing) => With(parameter, spacing?.Value);

    internal Node With(byte* parameter, CornerRadius? radius) => With(parameter, radius?.Value);

    internal Node With(byte* parameter, FontWeight? weight) => With(parameter, weight?.Value);

    internal Node With(byte* parameter, ValueRange? range) => With(parameter, range?.Value);

    internal Node With(byte* parameter, Key? key) => With(parameter, key?.Value);

    internal Node With(byte* parameter, KeyModifiers? modifiers) => With(parameter, modifiers?.Value());

    internal Node With(byte* parameter, Axes? axes) => With(parameter, axes?.Value());

    internal override VekaElement* Build()
    {
        List<Element> all = [];
        if (element is not null)
        {
            all.Add(element);
        }
        if (children is not null)
        {
            Flatten(children, all);
        }
        var scratch = new Scratch();
        var built = scratch.Array<nint>(all.Count);
        var count = 0;
        try
        {
            foreach (var child in all)
            {
                built[count] = (nint)child.Build();
                count++;
            }
            var parameters = scratch.Array<VekaParam>(values.Count);
            for (var i = 0; i < values.Count; i++)
            {
                parameters[i].name = (byte*)values[i].Name;
                values[i].Value.Write(&parameters[i].value, ref scratch);
            }
            // Veka takes the children, even on an error.
            var given = count;
            count = 0;
            return Check(Native.veka_element(name, parameters, (nuint)values.Count, (VekaElement**)built, (nuint)given));
        }
        finally
        {
            for (var i = 0; i < count; i++)
            {
                Native.veka_element_free((VekaElement*)built[i]);
            }
            scratch.Dispose();
        }
    }
}

/// <summary>An element changed by a function of Veka that the schema does not have.</summary>
internal sealed unsafe class Changed(Element element, Changed.Function change) : Element
{
    internal delegate VekaElement* Function(VekaElement* element, ref Scratch scratch);

    internal override VekaElement* Build()
    {
        var scratch = new Scratch();
        try
        {
            return Check(change(element.Build(), ref scratch));
        }
        finally
        {
            scratch.Dispose();
        }
    }
}

/// <summary>An element made by a function of Veka that the schema does not have.</summary>
internal sealed unsafe class Made(Made.Function make) : Element
{
    internal delegate VekaElement* Function(ref Scratch scratch);

    internal override VekaElement* Build()
    {
        var scratch = new Scratch();
        try
        {
            return Check(make(ref scratch));
        }
        finally
        {
            scratch.Dispose();
        }
    }
}
