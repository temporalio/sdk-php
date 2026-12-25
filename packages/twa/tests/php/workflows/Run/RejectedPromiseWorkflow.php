<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Promise;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RejectedPromiseWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        try {
            return yield Promise::all([Promise::reject(new \RuntimeException('rejected')), Promise::resolve(1)]);
        } catch (\RuntimeException $e) {
            return $e->getMessage();
        }
    }
}
