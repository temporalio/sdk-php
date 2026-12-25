<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EarlyLabelWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        yield $shop->label();
        $price = yield $shop->price();
        if ($price > 99.5) {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
