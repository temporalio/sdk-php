<?php

declare(strict_types=1);

namespace App\Callables;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReadCallableWorkflow
{
    private $call;

    #[WorkflowMethod]
    public function run()
    {
        $this->call = [$this, 'next'];

        return \is_array($this->call) ? 0 : ($this->call)(1);
    }

    public function next(int $value): int
    {
        return $value + 1;
    }
}
