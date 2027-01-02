using Xunit;
using static Veka.UI;

namespace Veka.Tests;

/// <summary>Each kind of parameter that C# writes in its own way, as an app would write it.</summary>
public class CatalogTests
{
    private sealed class Everything : View
    {
        private readonly State<double> number = new(4);
        private readonly State<Color> color = new(Color.Hex(0x336699));
        private readonly State<DateOnly> day = new(new(2027, 1, 2));
        private readonly State<string?> chosen = new(null);
        private readonly State<bool> open = new(false);

        protected override Element Body() => ScrollView(Axes.Vertical,
            VStack(spacing: Spacing.Small, alignment: StackAlignment.Leading,
                Text("Title").Font(Font.Title).FontWeight(FontWeight.Semibold).ForegroundStyle(Paint.Accent.Secondary),
                Verbatim("As it is").Help("A tip"),
                Markdown("**bold**"),
                TextField("Count", value: number.Binding, range: (0, 10), dragStep: 1),
                ColorPicker("Color", color.Binding),
                DatePicker("Day", day.Binding, from: new DateOnly(2026, 1, 1)),
                Picker("Choice", chosen.Binding, Text("One").Tag("one"), Text("Two").Tag("two")),
                Gauge(number.Value, range: (0, 10), label: "Level"),
                LazyVGrid(columns: 2, spacing: 4, children: [Text("1"), Text("2"), null, Text("3")]),
                Chart(BarMark("Jan", 3), BarMark("Feb", 5, color: Paint.Orange)),
                Button("Save", () => open.Value = true).KeyboardShortcut("s", KeyModifiers.Command | KeyModifiers.Shift),
                Button("Delete", () => { }, ButtonRole.Destructive).KeyboardShortcut(Key.DeleteForward),
                open.Value
                    ? Text("Saved")
                        .Transition(Transition.Move(Edge.Top).Combined(Transition.Opacity))
                        .Background(Paint.Fill)
                        .CornerRadius(CornerRadius.Medium)
                    : null,
                Text("Card").Padding(horizontal: Spacing.Large, vertical: 6).Apply(Card)))
            .Animation(Animation.Snappy.Delay(0.1), open.Value)
            .Alert("Sure?", open.Binding, message: "It is saved.", Button("Fine", () => open.Value = false));

        private static Element Card(Element view) => view.Material(Material.Regular).Opacity(0.9);
    }

    [Fact]
    public void EveryKindOfParameterIsUnderstood() => Ui.Run(() =>
    {
        using var screen = new Screen(() => new Everything(), 500, 1400);
        foreach (var text in new[] { "Title", "As it is", "Save", "Delete", "Card", "3" })
        {
            Assert.True(screen.Shows(text), $"{text} in:\n{screen.Texts}");
        }
        screen.Click("Save");
        Assert.True(screen.Shows("Saved") && screen.Shows("It is saved."), screen.Texts);
    });

    [Fact]
    public void AStateGoesToVekaAndBack()
    {
        static void Same<T>(T value) => Assert.Equal(value, Value.Of(value).To<T>());
        Same(true);
        Same(42);
        Same(-7L);
        Same(1.5);
        Same(2.5f);
        Same(3.25m);
        Same("text");
        Same<string?>(null);
        Same<int?>(null);
        Same<int?>(3);
        Same(DayOfWeek.Friday);
        Same<DayOfWeek?>(null);
        Same(Color.Hex(0x123456));
        Same(new DateOnly(2027, 1, 2));
        Same(new TimeOnly(13, 45));
        Same(Guid.Parse("3f2504e0-4f89-11d3-9a0c-0305e82c3301"));
        Same(new[] { 1, 2, 3 });
        Same(new[] { "a", "b" });
        Assert.Throws<ArgumentException>(() => Value.Of(new object()));
    }
}
