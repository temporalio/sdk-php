<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

trait TraitAliasPart
{
    public function label(string $name): string
    {
        return 'hello ' . $name;
    }
}

#[WorkflowInterface]
final class TraitAliasWorkflow
{
    use TraitAliasPart {
        label as baseLabel;
    }

    #[WorkflowMethod('TraitAlias')]
    public function run(string $name)
    {
        return [$this->label($name), $this->baseLabel($name)];
    }

    public function label(string $name): string
    {
        return 'own ' . $name;
    }
}
