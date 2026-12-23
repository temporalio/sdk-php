<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RethrowWorkflow
{
    #[WorkflowMethod('Rethrow')]
    public function run()
    {
        try {
            try {
                throw new \RuntimeException('e');
            } catch (\Throwable $e) {
                throw $e;
            }
        } catch (\RuntimeException $e) {
            return $e->getMessage();
        }
    }
}
