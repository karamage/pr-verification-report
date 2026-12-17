# The old implementation sends even 1,000 rows to the queue.
if [ "$1" -lt 1000 ]; then
    echo sync
else
    echo queue
fi
