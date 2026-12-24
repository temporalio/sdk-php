<?php

declare(strict_types=1);

namespace Example\Branches;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Selling
{
    #[WorkflowMethod]
    public function run()
    {
        $market = Workflow::newActivityStub(Market::class, ActivityOptions::new()->withStartToCloseTimeout(5));
        $price = yield $market->price();
        while ($price < 99.5) {
            $price = yield $market->price();
        }
        if ($price > 199.5) {
            yield $market->sell();
        }
    }
}
