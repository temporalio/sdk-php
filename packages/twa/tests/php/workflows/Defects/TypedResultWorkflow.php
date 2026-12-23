<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TypedResultWorkflow
{
    private ?int $value = null;

    #[WorkflowMethod]
    public function run(bool $set): int
    {
        if ($set) {
            $this->value = 3;
        }

        return $this->value;
    }
}
