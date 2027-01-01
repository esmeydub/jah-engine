<?php
final class FareCharge {
    public function addCents(&$total) { $total += 275; }
}
final class ExpenseCredit {
    public function addCents(&$total) { $total -= 50; }
}
final class MealCharge {
    public function addCents(&$total) { $total += 420; }
}
function postedExpenses($fare, $credit, $meal) {
    for ($journey = 0; $journey < 850; ++$journey) {
        yield $fare;
        yield $credit;
        if ($journey % 3 !== 0) {
            yield $meal;
        }
    }
}
$total = 0;
foreach (postedExpenses(new FareCharge(), new ExpenseCredit(), new MealCharge()) as $expense) {
    $expense->addCents($total);
}
echo $total;
