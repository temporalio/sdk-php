<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class Door
{
    private const WIDTH = 1;

    public function ownWidth(): int
    {
        return self::WIDTH;
    }
}

final class WideDoor extends Door
{
    private const WIDTH = 2;
}

#[WorkflowInterface]
final class PrivateConstantWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return (new WideDoor())->ownWidth();
    }
}
