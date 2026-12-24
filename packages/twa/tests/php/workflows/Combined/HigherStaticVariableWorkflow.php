<?php

declare(strict_types=1);

namespace App\Combined;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HigherStaticVariableWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $price = yield $shop->price();
        static $limit = 200;
        $limit++;
        if ($price > $limit) {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
