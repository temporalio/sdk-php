<?php

declare(strict_types=1);

namespace App\Callables;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AnonymousDataWorkflow
{
    private $call;

    #[WorkflowMethod]
    public function run()
    {
        $this->call = 'abs';
        $data = new class {
            private $call;

            public function last(): string
            {
                $this->call = [self::class, 'last'];

                return $this->call[1];
            }
        };

        return $data->last() . ($this->call)(-3);
    }
}
