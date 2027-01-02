using System.Runtime.CompilerServices;
using Xunit;
using static Veka.UI;

namespace Veka.Tests;

public class ViewTests
{
    private sealed class CounterView : View
    {
        private readonly State<int> clicks = new(0);

        protected override Element Body() => Button($"Clicks: {clicks.Value}", () => clicks.Value++);
    }

    [Fact]
    public void AClickChangesTheStateAndTheView() => Ui.Run(() =>
    {
        using var screen = new Screen(() => new CounterView());
        Assert.True(screen.Shows("Clicks: 0"), screen.Texts);
        screen.Click("Clicks: 0");
        screen.Click("Clicks: 1");
        Assert.True(screen.Shows("Clicks: 2"), screen.Texts);
    });

    private sealed class Parent : View
    {
        private readonly State<int> builds = new(0);

        protected override Element Body() =>
            VStack(Text($"Parent {builds.Value}"), Button("Build again", () => builds.Value++), new CounterView());
    }

    [Fact]
    public void AViewKeepsItsStatesWhenTheOneAroundIsBuiltAgain() => Ui.Run(() =>
    {
        using var screen = new Screen(() => new Parent());
        screen.Click("Clicks: 0");
        screen.Click("Build again");
        Assert.True(screen.Shows("Parent 1"), screen.Texts);
        Assert.True(screen.Shows("Clicks: 1"), screen.Texts);
        screen.Click("Clicks: 1");
        Assert.True(screen.Shows("Clicks: 2"), screen.Texts);
    });

    private sealed class Child(State<int> shared, string title) : View
    {
        private readonly State<int> received = shared;

        protected override Element Body() => Button($"{title} {received.Value}", () => received.Value++);
    }

    private sealed class Sharing : View
    {
        private readonly State<int> first = new(0);
        private readonly State<int> second = new(10);
        private readonly State<bool> other = new(false);

        protected override Element Body() => VStack(
            Text($"Sum {first.Value + second.Value}"),
            Button("Swap", () => other.Value = !other.Value),
            new Child(other.Value ? second : first, "Child"));
    }

    [Fact]
    public void AViewFollowsTheStateItReceives() => Ui.Run(() =>
    {
        using var screen = new Screen(() => new Sharing());
        screen.Click("Child 0");
        Assert.True(screen.Shows("Sum 11"), screen.Texts);
        screen.Click("Swap");
        screen.Click("Child 10");
        Assert.True(screen.Shows("Child 11") && screen.Shows("Sum 12"), screen.Texts);
    });

    private sealed class Names : View
    {
        private readonly State<List<string>> names = new(["Ada", "Bob"]);

        protected override Element Body() => VStack(
            Button("Reverse", () => names.Mutate(n => n.Reverse())),
            Button("Add", () => names.Mutate(n => n.Add("Cleo"))),
            ForEach(names.Value, n => HStack(Text(n), new CounterView()), id: n => n));
    }

    [Fact]
    public void AnItemKeepsItsStatesWhenItMoves() => Ui.Run(() =>
    {
        using var screen = new Screen(() => new Names());
        screen.Click("Clicks: 0");
        Assert.Equal(["Ada", "Clicks: 1", "Bob", "Clicks: 0"], Rows(screen));
        screen.Click("Reverse");
        Assert.Equal(["Bob", "Clicks: 0", "Ada", "Clicks: 1"], Rows(screen));
        screen.Click("Add");
        Assert.Equal(["Bob", "Clicks: 0", "Ada", "Clicks: 1", "Cleo", "Clicks: 0"], Rows(screen));

        static string[] Rows(Screen s) =>
            [.. s.Texts.Split('\n').Where(t => t is "Ada" or "Bob" or "Cleo" || t.StartsWith("Clicks", StringComparison.Ordinal)).Distinct2()];
    });

    private enum Size { Small, Large }

    private sealed class Form : View
    {
        private readonly State<string> name = new("");
        private readonly State<bool> sound = new(false);
        private readonly State<Size> size = new(Size.Small);
        private readonly State<double> volume = new(0.5);

        protected override Element Body() => VStack(spacing: 8,
            Text($"name={name.Value} sound={sound.Value} size={size.Value}"),
            TextField("Name", text: name.Binding),
            Toggle("Sound", sound.Binding),
            Slider(volume.Binding, (0, 1)),
            Picker("Size", size.Binding, PickerStyle.Segmented,
                Text("S").Tag(Size.Small),
                Text("L").Tag(Size.Large)));
    }

    [Fact]
    public void ControlsChangeTheStates() => Ui.Run(() =>
    {
        using var screen = new Screen(() => new Form());
        screen.Click(screen.Nodes().First(n => n.Role == "TextInput"));
        screen.Type("Zoé");
        screen.Click("Sound");
        screen.Click("L");
        Assert.True(screen.Shows("name=Zoé sound=True size=Large"), screen.Texts);
    });

    private sealed class Loader(TaskCompletionSource<string> answer) : View
    {
        private readonly State<string> status = new("waiting");

        protected override Element Body() => VStack(
            Text(status.Value),
            Button("Load", async () => status.Value = await answer.Task));
    }

    [Fact]
    public void AnAwaitInAnActionComesBackToTheInterface() => Ui.Run(() =>
    {
        var answer = new TaskCompletionSource<string>(TaskCreationOptions.RunContinuationsAsynchronously);
        using var screen = new Screen(() => new Loader(answer));
        screen.Click("Load");
        Assert.True(screen.Shows("waiting"), screen.Texts);
        Task.Run(() => answer.SetResult("done"));
        for (var i = 0; i < 200 && !screen.Shows("done"); i++)
        {
            Thread.Sleep(10);
            screen.Draw();
        }
        Assert.True(screen.Shows("done"), screen.Texts);
    });

    [Fact]
    public void AStateChangedOnAnotherThreadIsAnError() => Ui.Run(() =>
    {
        var state = new State<int>(0);
        var error = Task.Run(() => Record.Exception(() => state.Value = 1)).Result;
        Assert.IsType<InvalidOperationException>(error);
    });

    [Fact]
    public void OnWindowsTheThreadOfTheInterfaceIsSta()
    {
        if (OperatingSystem.IsWindows())
        {
            var state = ApartmentState.Unknown;
            var thread = new Thread(() =>
            {
                App.EnterSta();
                state = Thread.CurrentThread.GetApartmentState();
            });
            thread.SetApartmentState(ApartmentState.MTA);
            thread.Start();
            thread.Join();
            Assert.Equal(ApartmentState.STA, state);
        }
    }

    [Fact]
    public void TheExceptionOfAnActionGoesToTheApp() => Ui.Run(() =>
    {
        var errors = new List<string>();
        App.OnException = e => errors.Add(e.Message);
        using var screen = new Screen(() => Button("Fail", () => throw new InvalidOperationException("no luck")));
        screen.Click("Fail");
        Assert.Equal(["no luck"], errors);
    });

    [Fact]
    public void AWrongParameterIsAnException() => Ui.Run(() =>
    {
        string? error = null;
        App.OnException = e => error ??= e.Message;
        using var screen = new Screen(() => Image([1, 2, 3]));
        Assert.NotNull(error);
    });

    private sealed class Heavy(List<WeakReference> made, State<int> turn) : View
    {
        protected override Element Body()
        {
            var big = new byte[1000];
            made.Add(new WeakReference(big));
            return Button($"Turn {turn.Value}", () => turn.Value += big.Length / 1000);
        }
    }

    [Fact]
    public void WhatTheViewsNoLongerUseIsFreed() => Ui.Run(() =>
    {
        var made = new List<WeakReference>();
        Use(made);
        GC.Collect();
        GC.WaitForPendingFinalizers();
        GC.Collect();
        Assert.True(made.Count > 20);
        Assert.Equal(0, made.Count(m => m.IsAlive));

        [MethodImpl(MethodImplOptions.NoInlining)]
        static void Use(List<WeakReference> made)
        {
            var turn = new State<int>(0);
            using var screen = new Screen(() => new Heavy(made, turn));
            for (var i = 0; i < 20; i++)
            {
                screen.Click($"Turn {i}");
            }
            Assert.True(screen.Shows("Turn 20"), screen.Texts);
        }
    });

    [Fact]
    public void ColorsGradientsThemesAndMaterialsAreDrawn() => Ui.Run(() =>
    {
        var ocean = new Theme("Ocean") { Colors = { ["Accent"] = (Color.Hex(0x0000FF), Color.Hex(0x0000FF)) } };
        using var screen = new Screen(() => VStack(spacing: 0,
            Rectangle().Fill(Color.Hex(0xFF0000)).Frame(100, 50),
            Rectangle().Fill(Paint.Accent).Frame(100, 50),
            Rectangle().Fill(Paint.LinearGradient(UnitPoint.Leading, UnitPoint.Trailing, Color.Hex(0x00FF00), Color.Hex(0x00FF00))).Frame(100, 50),
            Text("M").Frame(100, 50).Material(Material.AbstractWaves.Palette(WavesPalette.Ocean).Speed(0))).Theme(ocean),
            100, 200);
        Assert.Equal((255, 0, 0), screen.Pixel(50, 25));
        Assert.Equal((0, 0, 255), screen.Pixel(50, 75));
        Assert.Equal((0, 255, 0), screen.Pixel(50, 125));
    });
}

internal static class Repeats
{
    /// <summary>Without the same text twice in a row: a button, then the text in it.</summary>
    internal static IEnumerable<string> Distinct2(this IEnumerable<string> texts)
    {
        string? last = null;
        foreach (var t in texts)
        {
            if (t != last)
            {
                yield return last = t;
            }
        }
    }
}
