<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class DoubledPrice
{
    public function __construct(
        public int $value { set => $value * 2; },
    ) {}
}

#[WorkflowInterface]
final class PromotedHookWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(1);

        return new DoubledPrice(2)->value;
    }
}
