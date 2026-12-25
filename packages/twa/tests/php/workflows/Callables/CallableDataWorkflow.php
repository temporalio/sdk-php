<?php

declare(strict_types=1);

namespace App\Callables;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CallableDataWorkflow
{
    private $names;

    #[WorkflowMethod]
    public function run()
    {
        $this->names = [self::class, 'run'];

        return [$this->names[1], $this->last([self::class, 'run'])];
    }

    private function last(array $names): string
    {
        return $names[1];
    }
}
