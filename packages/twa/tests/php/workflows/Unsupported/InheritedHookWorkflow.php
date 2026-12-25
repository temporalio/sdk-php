<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class FixedPrice
{
    public int $value {
        get => 7;
    }
}

final class LoweredPrice extends FixedPrice
{
    public int $value = 3;
}

#[WorkflowInterface]
final class InheritedHookWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(1);

        return new LoweredPrice()->value;
    }
}
