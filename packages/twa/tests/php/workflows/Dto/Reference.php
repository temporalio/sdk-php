<?php

declare(strict_types=1);

namespace App\Dto;

final class Reference
{
    public int|string $id;
    public bool|array|null $flag = null;
}
