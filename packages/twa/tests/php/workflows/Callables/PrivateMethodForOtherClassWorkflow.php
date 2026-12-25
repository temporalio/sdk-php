<?php

declare(strict_types=1);

namespace App\Callables;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PrivateMethodForOtherClassWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return (new Doubler([$this, 'hidden']))->apply(1);
    }

    private function hidden(int $value): int
    {
        return $value;
    }
}
