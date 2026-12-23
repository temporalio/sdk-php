<?php

declare(strict_types=1);

namespace App\Unsupported;

use App\GreetingStubs;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TraitAdaptationWorkflow
{
    use GreetingStubs {
        greet as protected hello;
    }

    #[WorkflowMethod]
    public function run(string $name)
    {
        return yield from $this->hello($name);
    }
}
