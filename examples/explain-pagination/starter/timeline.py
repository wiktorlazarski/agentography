PAGE_SIZE = 2


def page(events, after=None):
    remaining = [event for event in sorted(events) if after is None or event > after]
    batch = remaining[:PAGE_SIZE]
    cursor = batch[-1] if len(remaining) > PAGE_SIZE else None
    return batch, cursor


if __name__ == "__main__":
    events = [("09:00", "c"), ("09:05", "d"), ("09:00", "a"), ("09:00", "b")]
    cursor = None
    while True:
        batch, cursor = page(events, after=cursor)
        print([event_id for _, event_id in batch], "next:", cursor)
        if cursor is None:
            break
