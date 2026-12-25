<?php

declare(strict_types=1);

namespace Example\Rounds;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Prices
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $shop = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        while ((yield $shop->execute('price')) > 1.5) {
            yield Workflow::timer(60);
        }
    }
}
