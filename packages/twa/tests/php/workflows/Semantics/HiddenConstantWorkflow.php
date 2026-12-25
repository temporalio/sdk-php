<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class Gate
{
    private const WIDTH = 1;

    public function width(): int
    {
        return static::WIDTH;
    }
}

final class WideGate extends Gate
{
    private const WIDTH = 2;
}

#[WorkflowInterface]
final class HiddenConstantWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return (new WideGate())->width();
    }
}
