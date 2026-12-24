<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RefundWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        try {
            $price = yield $shop->price();
        } catch (ActivityFailure) {
            yield $shop->label();
            yield $shop->refund();

            return;
        }
        if ($price > 99.5) {
            yield $shop->refund();
        } else {
            yield $shop->ship();
        }
    }
}
