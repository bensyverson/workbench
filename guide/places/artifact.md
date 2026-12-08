# In an artifact host: the Workbench type

**This place is not ready yet.** This page says what it will do and what to do today.

## What it will do

The Workbench page will be an artifact type. You will make an artifact from it with `create_from_type`, then publish only your `.bench` files and the package manifest with `publish_files`. The page checks the files itself and shows its diagnostics. You never publish the page's own code: it comes from the type.

If you also have a code sandbox with a shell (such as a code tool that runs commands), you will run `wb bench check` there first (`guide/places/shell.md`), then publish.

## What it waits on

- **The page must load content files.** Today the page reads its Bench files from a block inside its own HTML. A type needs it to read sibling files listed in a manifest, and to save edits back to them. That is not built.
- **The type must be set up** in the organization that offers it. Until then `list_types` shows no "Workbench" type, and `guide/SKILL.md` will not send you here.

## What to do today

1. **If you can run commands**, you are in the shell place: follow `guide/places/shell.md`. Build the page with `wb bundle` and hand the person the file.
2. **If you cannot**, write the files anyway (`guide/start.md`), and tell the person plainly: the files are not checked, and they need a machine with `wb` to check them and build the page (`guide/places/shell.md`, "Install"). Do not publish an HTML page you did not write: the artifact tools refuse a file they cannot read, and the page's core is a binary.

## The page's own agent

When this place works, the page will have its own Ask box. Tell the person they can keep asking the page for changes there.
