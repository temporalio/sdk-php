<?php

declare(strict_types=1);

namespace App\Combined;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OtherPaidFieldWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $order = yield $shop->order();
        $field = 1;
        $isPaid = static fn(array $row) => $row[$field];
        if (array_filter([$order], $isPaid) !== []) {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
