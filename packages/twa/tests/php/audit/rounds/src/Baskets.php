<?php

declare(strict_types=1);

namespace Example\Rounds;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Baskets
{
    #[WorkflowMethod]
    public function start(): \Generator
    {
        $shop = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        $rounds = 0;
        while ($rounds < 9) {
            $rounds = yield $shop->execute('count');
            $basket = yield $shop->execute('basket');
            if ($basket['isPaid']) {
                yield $shop->execute('send');
            }
        }
    }
}
