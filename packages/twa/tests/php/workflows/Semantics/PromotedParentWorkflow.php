<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class Parcel
{
    public function __construct(private int $weight)
    {
    }

    public function weight(): int
    {
        return $this->weight;
    }
}

final class Letter extends Parcel
{
    public function __construct()
    {
        parent::__construct(5);
    }
}

#[WorkflowInterface]
final class PromotedParentWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return (new Letter())->weight();
    }
}
