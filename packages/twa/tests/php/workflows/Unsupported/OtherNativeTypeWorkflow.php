<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OtherNativeTypeWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return $this->twice(\uniqid());
    }

    private function twice(int $value): int
    {
        return $value * 2;
    }
}
