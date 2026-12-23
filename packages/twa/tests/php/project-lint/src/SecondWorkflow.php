<?php

declare(strict_types=1);

namespace Example;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SecondWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return [Clock::now(), random_int(1, 6), rand()];
    }
}
