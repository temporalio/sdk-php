<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownExceptionMessageWorkflow
{
    #[WorkflowMethod]
    public function run($value): string
    {
        try {
            throw new \RuntimeException($value);
        } catch (\RuntimeException $error) {
            return $error->getMessage() === 'two' ? 'two' : 'other';
        }
    }
}
