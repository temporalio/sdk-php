<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CaughtTypeErrorWorkflow
{
    private int $count = 0;

    #[WorkflowMethod]
    public function run(bool $flag)
    {
        try {
            $this->count = null;
        } catch (\TypeError) {
            return 0;
        }

        return 1;
    }

}
