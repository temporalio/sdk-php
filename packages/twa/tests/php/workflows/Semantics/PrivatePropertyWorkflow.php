<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class Purse
{
    private int $coins = 7;
}

final class LeatherPurse extends Purse
{
    public function isEmpty(): bool
    {
        return !isset($this->coins);
    }
}

#[WorkflowInterface]
final class PrivatePropertyWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return (new LeatherPurse())->isEmpty();
    }
}
