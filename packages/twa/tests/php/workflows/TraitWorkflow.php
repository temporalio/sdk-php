<?php

declare(strict_types=1);

namespace App;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TraitWorkflow
{
    use GreetingStubs;

    public function __construct()
    {
        $this->activities = $this->stub();
    }

    #[WorkflowMethod('Trait')]
    public function run(string $name)
    {
        return yield from $this->greet($name);
    }
}
