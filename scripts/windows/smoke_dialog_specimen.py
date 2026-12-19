"""Dialog: check native focus separately from the caller's close notification."""
import json

from smoke_session import eventually
from smoke_windows import capture, click, helpers, named
from specimen_cli import read_tree, run, save_frame


def focused(tree, label):
    return any(node['focused'] for node in named(tree, label, 'Button'))


def check(probe, case, args):
    """Exercise modality, re-entry, and focus return with changing triggers."""
    request = probe.automation.request

    def wait(predicate, description):
        last = None

        def read():
            nonlocal last
            tree = read_tree(probe)
            if tree is not None:
                last = tree
            return tree if tree and predicate(tree) else None

        try:
            return eventually(read, description)
        except (AssertionError, TimeoutError):
            (probe.out / 'last-tree.json').write_text(json.dumps(last, indent=2), encoding='utf-8')
            raise

    def in_dialog(label):
        tree = wait(lambda nodes: focused(nodes, label) and all(
            len(matches := named(nodes, name, 'Button')) == 1 and matches[0]['enabled']
            and matches[0]['bounds'][3] == round(32 * probe.scale)
            for name in ('Cancel', 'Publish')), f'{case}: expected enabled buttons, focus on {label}')
        assert not named(tree, 'Edit draft') and not named(tree, 'Open dialog'), 'Background exposed'
        return tree

    wait(lambda t: named(t, 'Edit draft', 'Button'), 'Missing background button before opening')
    request('invoke Edit draft')
    wait(lambda t: named(t, 'Published: 0 / Edits: 1'), 'Background action not wired')
    before = probe.snapshot('before')
    reduced = bool(named(before, 'Reduced motion', 'Text'))
    assert reduced != bool(named(before, 'Full motion', 'Text')), 'Missing motion setting'
    assert not args.reduced_motion or reduced
    ox, oy = helpers.client_origin(probe.hwnd)

    def center(tree, label):
        x, y, w, h = named(tree, label, 'Button')[0]['bounds']
        return round(x - ox + w / 2), round(y - oy + h / 2)

    modes = ('escape', 'cancel', 'scrim', 'invoke', 'pointer', 'confirm') if case == 'standard' else ('confirm',)
    published = 0
    for i, mode in enumerate(modes, 1):
        request('focus Open dialog')
        wait(lambda t: focused(t, 'Open dialog'), 'Trigger not focused')
        request('invoke Open dialog')
        in_dialog('Cancel')
        probe.snapshot(mode + '-open')
        probe.key(0x09)
        tree = in_dialog('Publish')
        save_frame(probe, mode + '-primary')
        if case == 'standard':
            probe.key(0x09)
            in_dialog('Cancel')
            save_frame(probe, mode + '-open')
        if mode == 'escape':
            probe.key(0x1B)
        elif mode == 'cancel':
            request('invoke Cancel')
        elif mode == 'scrim':
            click(probe.hwnd, *center(before, 'Edit draft'))
        elif mode == 'invoke':
            request('invoke Publish')
            published += 1
        elif mode == 'pointer':
            point = center(tree, 'Publish')
            click(probe.hwnd, *point)
            click(probe.hwnd, *point)  # The exiting surface must not confirm again.
            published += 1
            if not (reduced or args.high_contrast_preview or args.dark):
                def disabled_frame():
                    frame = capture(probe.hwnd, output_size=None)
                    # The accent loses its blue fill while the panel is still visible.
                    x, y = point
                    fill = frame.getpixel((x - round(26 * probe.scale), y))
                    panel = frame.getpixel((x, y - round(24 * probe.scale)))
                    return frame if max(fill) - min(fill) < 5 and panel[0] - fill[0] > 25 else None
                eventually(disabled_frame, 'Missing disabled primary during exit').save(probe.out / 'exit.png')
        else:
            if case == 'standard':
                probe.key(0x09)
                in_dialog('Publish')
            probe.key(0x0D)
            published += 1
            if case == 'reopen':
                in_dialog('Cancel')
                probe.snapshot('reopened')
                probe.key(0x1B)

        # A UIA enumeration can straddle the focus event and the status update.
        # Wait for both instead of accepting focus and asserting on a stale label.
        unavailable = case in ('hide', 'remove', 'disable')
        # The trigger may receive transient focus before the caller's handoff.
        # Require the final target and one request, not a specific event coalescing order.
        returns = (0, 1) if case == 'handoff' else (0 if unavailable else i,)
        statuses = [f'Requests: {i} / Returns: {n}' for n in returns]
        tree = wait(lambda t: named(t, 'Edit draft', 'Button') and named(t, 'Dialog closed')
                    and any(named(t, status) for status in statuses)
                    and not named(t, 'Cancel') and not named(t, 'Publish')
                    and focused(t, 'Open dialog') == (not unavailable and case != 'handoff')
                    and (case != 'handoff' or focused(t, 'Edit draft')),
                    f'{case}/{mode}: missing {statuses} or incorrect keyboard focus')
        probe.snapshot(mode + '-closed')
        assert named(tree, f'Published: {published} / Edits: 1'), 'Wrong action count'
        if case == 'disable':
            assert not named(tree, 'Open dialog', 'Button')[0]['enabled']
        if case in ('hide', 'remove'):
            assert not named(tree, 'Open dialog'), 'Unavailable trigger exposed'
        if unavailable:
            request('focus Edit draft')
            wait(lambda t: focused(t, 'Edit draft'), 'Background still modal')
    save_frame(probe, 'closed')


if __name__ == '__main__':
    run('dialog', check, cases=('standard', 'disable', 'hide', 'remove', 'redirect', 'handoff', 'reopen'))
