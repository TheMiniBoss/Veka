# Empty, loading and error states

### VG-STATE-01 (must) Distinguish an empty collection from a failed request.

An empty list alone cannot explain what happened. Choose the message only after identifying the state.

| State | Message | Useful action |
| --- | --- | --- |
| First use | No projects yet | Create project |
| Completed work | All uploads finished | View files |
| Filter excludes all rows | No uploads match this filter | Clear filter |
| Still waiting | Looking for updates… | Cancel if the request can stop |
| No matching release | No installer is available for this system | Choose another system |
| Request failed | Couldn’t load the release list. | Retry |

### VG-LOADING-01 (should) Show progress at the scope of the work.

Use an indeterminate `ProgressView` while discovering the total. Show a fraction, count or measured percentage when the total is known. A row downloading a file needs a row-level indicator. Keep the rest of the window usable.

When refreshing, leave existing results in place if they are still useful and identify them as previous results. Stop the indicator on completion, failure or cancellation. If Cancel takes time, show “Stopping…” until the work actually stops.

When the work belongs to one Abstract Waves surface, such as a card being rendered, mark the surface instead of adding a spinner beside it: `.working(isRendering)` makes its waves flow and take their color until the work ends. Keep a label such as “Rendering, 64 %” on the surface.

### VG-ERROR-01 (must) Explain what happened and preserve a path to recovery.

Identify the failed operation, say what was preserved and provide a next action. “Couldn’t upload 2 files. The other 8 are online.” pairs naturally with “Retry 2 files”. A retry should leave the eight completed uploads alone.

Keep a blocking error visible until it can be addressed. Place a field error by its field, a collection error in the collection and a whole-window error only where the entire task is blocked.
