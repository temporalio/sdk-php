<?php

declare(strict_types=1);

namespace App;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MessageWorkflow
{
    #[WorkflowMethod]
    public function run(): void
    {
        throw new \RuntimeException("oops\n         -> the workflow returns 42\r\t");
    }
}
