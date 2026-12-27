# Paper Plane

A send button that folds into a paper plane and flies away.

![Paper Plane](Preview.png)

Activate `veka/paper-plane` in your project (**Add-ons and plugins** in Veka Editor), then:

```
import "@veka/paper-plane" as Pp

view App {
    @State var messages = 0

    VStack(alignment: .leading, spacing: .medium) {
        Text("Messages sent: \(messages)")
        Pp.PaperPlane(title: "Send", sent: "Sent")
            .on(send) { messages += 1 }
    }
}
```

- `send` comes at the click, before the flight.
- `title`, `sent` (its title afterwards), `tint`, `width`, `height`.
- `distance`: how far the plane flies to the right, above the views that are there. Leave it that room.

A sheet that closes at once would cut the flight: close it about two seconds later.
