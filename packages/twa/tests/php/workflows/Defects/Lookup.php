<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Activity\ActivityMethod;
use Temporal\Activity\LocalActivityInterface;

#[LocalActivityInterface]
interface Lookup
{
    #[ActivityMethod('nearest')]
    public function nearest();
}
