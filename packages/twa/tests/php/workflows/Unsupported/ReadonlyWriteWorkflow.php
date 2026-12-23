<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReadonlyWriteWorkflow
{
    private readonly int $value;

    public function __construct()
    {
        $this->value = 1;
    }

    #[WorkflowMethod]
    public function run()
    {
        $this->value = 2;

        return $this->value;
    }
}
