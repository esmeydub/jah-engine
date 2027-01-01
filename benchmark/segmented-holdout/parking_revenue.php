<?php
final class HourlyTicket { public function total(&$cents) { $cents += 340; } }
final class PermitRebate { public function total(&$cents) { $cents -= 120; } }
final class WeekendTicket { public function total(&$cents) { $cents += 215; } }
function dailyTickets($hourly, $rebate, $weekend) {
    for ($date = 1; $date <= 800; ++$date) {
        yield ($date % 7 <= 1) ? $weekend : $hourly;
        yield $rebate;
        yield $hourly;
    }
}
$cents = 0;
foreach (dailyTickets(new HourlyTicket(), new PermitRebate(), new WeekendTicket()) as $ticket) {
    $ticket->total($cents);
}
echo $cents;
