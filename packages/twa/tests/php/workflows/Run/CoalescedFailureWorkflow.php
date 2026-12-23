<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CoalescedFailureWorkflow
{
    #[WorkflowMethod('CoalescedFailure')]
    public function run(bool $nested)
    {
        try {
            throw new \RuntimeException('outer', 0, $nested ? new \LogicException('inner') : null);
        } catch (\RuntimeException $failure) {
            return $this->text($failure->getPrevious() ?? $failure);
        }
    }

    private function text(\Throwable $error): string
    {
        return $error->getMessage();
    }
}
