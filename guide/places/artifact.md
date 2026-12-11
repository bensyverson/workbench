# In an artifact host: the Workbench type

**This place is not ready yet.** This page says what it will do and what to do today.

## What it will do

The Workbench page will be an artifact type. You will make an artifact from it with `create_from_type`, then publish only your `.bench` files and the package manifest with `publish_files`. The page checks the files itself and shows its diagnostics. You never publish the page's own code: it comes from the type.

If you also have a code sandbox with a shell (such as a code tool that runs commands), you will run `wb bench check` there first (`guide/places/shell.md`), then publish.

## What it waits on

- **The page must load content files.** Today the page reads its Bench files from a block inside its own HTML. A type needs it to read sibling files listed in a manifest, and to save edits back to them. That is not built.
- **The type must be set up** in the organization that offers it. Until then `list_types` shows no "Workbench" type, and `guide/SETUP.md` will not send you here.

## Publishing a built page: declare what it uses

If you publish the page `wb bundle` built (with `publish_files`, from its path), the host does nothing for a capability the page has not declared: Download and the page's Actions need `downloads`, its Ask box needs `sample`. After the publish, call `declare_capabilities` with exactly the object `wb bundle` printed on its `artifact declaration:` line. Copy it; do not write it from memory. The line is computed from what the files you bundled use, and it is the only place that list shows: `wb check` wants a workbench file and refuses a single Program, and `wb bench check` prints no such line. A Program that keeps values between visits (`persist`) adds `db` and `user`, and one that gives the person a file adds nothing beyond `downloads`.

```bench-shape
artifact declaration: <json>        # the line wb bundle prints after "wrote <page>.html"
declare_capabilities(<that json>)   # once, after the page is published, and again after a republish that changes the page's uses
```

Then open the artifact and press Download once to see that it answers.

## What to do today

1. **If you can run commands**, you are in the shell place: follow `guide/places/shell.md`. Build the page with `wb bundle` and hand the person the file.
2. **If you cannot**, write the files anyway (`guide/start.md`), and tell the person plainly: the files are not checked, and they need a machine with `wb` to check them and build the page (`guide/places/shell.md`, "Install"). Do not publish an HTML page you did not write: the artifact tools refuse a file they cannot read, and the page's core is a binary.

## The page's own agent

When this place works, the page will have its own Ask box. Tell the person they can keep asking the page for changes there.
