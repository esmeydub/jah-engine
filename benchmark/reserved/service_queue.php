<?php
final class AssignTicket {
    public function apply(&$pending) { $pending += 5; }
}
final class ResolveTicket {
    public function apply(&$pending) { $pending -= 2; }
}
function ticketUpdates($assign, $resolve) {
    for ($round = 0; $round < 900; ++$round) {
        yield $assign;
        yield $resolve;
        if ($round % 4 === 0) {
            yield $assign;
        }
    }
}
$pending = 0;
foreach (ticketUpdates(new AssignTicket(), new ResolveTicket()) as $ticket) {
    $ticket->apply($pending);
}
echo $pending;
