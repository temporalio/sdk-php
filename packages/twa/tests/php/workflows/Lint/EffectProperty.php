<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EffectProperty
{
    private \Closure $pick;

    public function __construct()
    {
        $this->pick = fn () => time();
    }

    #[WorkflowMethod]
    public function run()
    {
        return yield \Temporal\Workflow::sideEffect($this->pick);
    }
}
