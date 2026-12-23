<?php

declare(strict_types=1);

namespace App\Names;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StandardCanFinish
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        yield Workflow::timer(1);

        return 1;
    }
}
