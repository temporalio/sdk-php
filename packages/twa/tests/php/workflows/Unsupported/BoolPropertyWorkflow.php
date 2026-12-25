<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class BoolPropertyWorkflow
{
    private int $count = 0;

    #[WorkflowMethod]
    public function run(bool $flag)
    {
        $this->count = $flag;

        return $this->count;
    }

}
